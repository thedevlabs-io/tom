//! What goes between Tom and its engine for the bigger models. Every message says first how many bytes it has.
//!
//! The start goes this way too, and not as an argument: every user of the computer can see those, and it has the user's
//! words.

use std::io::{ErrorKind, Read, Write};
use std::path::PathBuf;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::failure::Failure;
use crate::language::Language;
use crate::transcript::RecognisedWord;

/// How Tom starts its engine.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EngineStart {
    pub model: PathBuf,
    pub voice_detector: PathBuf,
    pub language: Language,
    pub vocabulary: Vec<String>,
    /// Whether it uses the model once before it says that it is ready.
    pub warms_up: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum EngineAnswer {
    Ready,
    /// The model has run once. A difficult piece needs several runs, and each can take long on a slow computer.
    Working,
    Words(Vec<RecognisedWord>),
    Problem(String),
}

/// More than any sound or start has. A damaged length must not take all the memory.
const LONGEST_MESSAGE: u32 = 64 << 20;

pub fn write<T: Serialize>(message: &T, pipe: &mut impl Write) -> Result<(), Failure> {
    write_bytes(&serde_json::to_vec(message)?, pipe)
}

/// Returns nothing once the other side has closed the pipe.
pub fn read<T: DeserializeOwned>(pipe: &mut impl Read) -> Result<Option<T>, Failure> {
    Ok(read_bytes(pipe)?.map(|message| serde_json::from_slice(&message)).transpose()?)
}

pub fn write_sound(samples: &[f32], pipe: &mut impl Write) -> Result<(), Failure> {
    let bytes: Vec<u8> = samples.iter().flat_map(|sample| sample.to_le_bytes()).collect();
    write_bytes(&bytes, pipe)
}

pub fn read_sound(pipe: &mut impl Read) -> Result<Option<Vec<f32>>, Failure> {
    let samples = |bytes: Vec<u8>| bytes.as_chunks().0.iter().map(|sample| f32::from_le_bytes(*sample)).collect();
    Ok(read_bytes(pipe)?.map(samples))
}

fn write_bytes(message: &[u8], pipe: &mut impl Write) -> Result<(), Failure> {
    let length = u32::try_from(message.len()).ok().filter(|&length| length <= LONGEST_MESSAGE);
    let length = length.ok_or_else(|| Failure::new("The sound is too long for the model."))?;
    pipe.write_all(&length.to_le_bytes())?;
    pipe.write_all(message)?;
    Ok(pipe.flush()?)
}

fn read_bytes(pipe: &mut impl Read) -> Result<Option<Vec<u8>>, Failure> {
    let mut length = [0; 4];
    if !fill(&mut length, pipe)? {
        return Ok(None);
    }
    let length = u32::from_le_bytes(length);
    if length > LONGEST_MESSAGE {
        return Err(Failure::new("The model gave an unexpected answer."));
    }
    let mut message = vec![0; length as usize];
    Ok(fill(&mut message, pipe)?.then_some(message))
}

/// Returns whether everything arrived before the end.
fn fill(buffer: &mut [u8], pipe: &mut impl Read) -> Result<bool, Failure> {
    match pipe.read_exact(buffer) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == ErrorKind::UnexpectedEof => Ok(false),
        Err(error) => Err(error.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_the_trip_between_processes() {
        let start = EngineStart {
            model: "model.gguf".into(),
            voice_detector: "voice.gguf".into(),
            language: Language::English,
            vocabulary: vec!["Karthik".into()],
            warms_up: true,
        };
        let answers = [
            EngineAnswer::Ready,
            EngineAnswer::Working,
            EngineAnswer::Words(vec![RecognisedWord::new("Hello.", 0.5, 1.0)]),
            EngineAnswer::Problem("No memory.".into()),
        ];
        let sounds =
            [vec![0.5, -0.25, 1.0], Vec::new(), (0..60_000_u16).map(|index| f32::from(index) / 60_000.0).collect()];
        let mut pipe = Vec::new();
        write(&start, &mut pipe).unwrap();
        for answer in &answers {
            write(answer, &mut pipe).unwrap();
        }
        for sound in &sounds {
            write_sound(sound, &mut pipe).unwrap();
        }
        let mut pipe = pipe.as_slice();
        assert_eq!(read(&mut pipe).unwrap(), Some(start));
        for answer in answers {
            assert_eq!(read(&mut pipe).unwrap(), Some(answer));
        }
        for sound in sounds {
            assert_eq!(read_sound(&mut pipe).unwrap(), Some(sound));
        }
        assert_eq!(read_sound(&mut pipe).unwrap(), None);
    }

    #[test]
    fn does_not_trust_a_damaged_message() {
        assert_eq!(read_sound(&mut [100, 0, 0, 0, 1, 2].as_slice()).unwrap(), None);
        assert!(read_sound(&mut [0xFF; 8].as_slice()).is_err());
        assert!(read::<EngineAnswer>(&mut [3, 0, 0, 0, b'a', b'b', b'c'].as_slice()).is_err());
    }
}
