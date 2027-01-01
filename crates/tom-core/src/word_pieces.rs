//! Cuts a text into the pieces that the voice was trained with, exactly as the library of its makers does. That library would
//! add as much to Tom as the whole voice.

use std::collections::HashMap;

use serde_json::Value;

/// Stands for the space before a word.
const SPACE: char = '▁';
/// The first of 256 pieces that stand for one byte each. They spell letters that have no piece of their own.
const FIRST_BYTE: &str = "<0x00>";
/// Makes spelling a letter less likely than every other way.
const PENALTY: f64 = 10.0;

pub struct WordPieces {
    names: Vec<String>,
    /// The number of each piece, and how likely it is.
    known: HashMap<String, (u32, f64)>,
    longest: usize,
    first_byte: u32,
    /// How likely it is that a letter has to be spelled.
    spelling: f64,
}

/// The likeliest way to write a word up to some place.
struct Way {
    score: f64,
    start: usize,
    /// Nothing means that the letter is spelled.
    piece: Option<u32>,
}

impl WordPieces {
    /// Reads a `tokenizer.json`. Returns nothing if it isn't one of this kind.
    pub fn read(file: &[u8]) -> Option<Self> {
        let content: Value = serde_json::from_slice(file).ok()?;
        let pieces = content["model"]["vocab"].as_array()?.iter();
        let pieces: Vec<(String, f64)> =
            pieces.map(|piece| Some((piece[0].as_str()?.to_owned(), piece[1].as_f64()?))).collect::<Option<_>>()?;
        let known: HashMap<_, _> =
            pieces.iter().zip(0..).map(|((name, score), number)| (name.clone(), (number, *score))).collect();
        Some(Self {
            longest: pieces.iter().map(|(name, _)| name.len()).max()?,
            first_byte: known.get(FIRST_BYTE)?.0,
            spelling: pieces.iter().map(|(_, score)| *score).fold(0.0, f64::min) - PENALTY,
            names: pieces.into_iter().map(|(name, _)| name).collect(),
            known,
        })
    }

    pub fn pieces(&self, text: &str) -> Vec<u32> {
        let text: String =
            [SPACE].into_iter().chain(text.chars().map(|letter| if letter == ' ' { SPACE } else { letter })).collect();
        let starts: Vec<usize> = text.match_indices(SPACE).map(|(start, _)| start).chain([text.len()]).collect();
        starts.windows(2).flat_map(|word| self.pieces_of_word(&text[word[0]..word[1]])).collect()
    }

    pub fn text(&self, pieces: &[u32]) -> String {
        let mut bytes = Vec::new();
        for &piece in pieces {
            match u8::try_from(piece.wrapping_sub(self.first_byte)) {
                Ok(byte) => bytes.push(byte),
                Err(_) => bytes.extend(self.names.get(piece as usize).map_or(&b""[..], |name| name.as_bytes())),
            }
        }
        let text = String::from_utf8_lossy(&bytes).replace(SPACE, " ");
        text.strip_prefix(' ').map(str::to_owned).unwrap_or(text)
    }

    fn pieces_of_word(&self, word: &str) -> Vec<u32> {
        let places: Vec<usize> = word.char_indices().map(|(place, _)| place).chain([word.len()]).collect();
        let mut ways = vec![Way { score: 0.0, start: 0, piece: None }];
        for end in 1..places.len() {
            let mut best = Way { score: ways[end - 1].score + self.spelling, start: end - 1, piece: None };
            for start in (0..end).filter(|&start| places[end] - places[start] <= self.longest) {
                if let Some(&(piece, likelihood)) = self.known.get(&word[places[start]..places[end]])
                    && ways[start].score + likelihood > best.score
                {
                    best = Way { score: ways[start].score + likelihood, start, piece: Some(piece) };
                }
            }
            ways.push(best);
        }
        let mut parts = Vec::new();
        let mut end = ways.len() - 1;
        while end > 0 {
            let Way { start, piece, .. } = ways[end];
            parts.push((piece, &word[places[start]..places[end]]));
            end = start;
        }
        let spelled = |letter: &str| letter.bytes().map(|byte| self.first_byte + u32::from(byte)).collect();
        parts
            .into_iter()
            .rev()
            .flat_map(|(piece, letter)| piece.map_or_else(|| spelled(letter), |piece| vec![piece]))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small relative of the real file, which is part of the voice and not of Tom.
    fn pieces() -> WordPieces {
        let bytes = (0..=255).map(|byte| format!("<0x{byte:02X}>"));
        let mut vocabulary: Vec<Value> = bytes.map(|name| serde_json::json!([name, 0.0])).collect();
        for (name, score) in [
            ("▁", -2.0),
            ("▁the", -3.0),
            ("▁t", -3.5),
            ("he", -4.0),
            ("h", -6.0),
            ("e", -5.0),
            ("s", -4.0),
            ("t", -5.0),
        ] {
            vocabulary.push(serde_json::json!([name, score]));
        }
        WordPieces::read(&serde_json::to_vec(&serde_json::json!({"model": {"vocab": vocabulary}})).unwrap()).unwrap()
    }

    #[test]
    fn takes_the_likeliest_pieces() {
        let pieces = pieces();
        assert_eq!(pieces.pieces("the tests"), [257, 258, 261, 262, 263, 262]);
        assert_eq!(pieces.pieces(""), [256]);
    }

    #[test]
    fn spells_letters_that_have_no_piece() {
        let pieces = pieces();
        assert_eq!(pieces.pieces("é"), [256, 0xC3, 0xA9]);
        for text in ["the tests", "é t", "", "the  he"] {
            assert_eq!(pieces.text(&pieces.pieces(text)), text);
        }
    }

    #[test]
    fn refuses_other_files() {
        for file in ["", "{}", r#"{"model":{"vocab":[["a",0]]}}"#] {
            assert!(WordPieces::read(file.as_bytes()).is_none());
        }
    }
}
