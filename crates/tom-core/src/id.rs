use std::fmt;

use serde::{Deserialize, Serialize};

/// Names a dictation, a meeting or a word, for as long as it exists. A random UUID in capitals.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Id(String);

impl Id {
    #[expect(clippy::new_without_default, reason = "every new one is different")]
    pub fn new() -> Self {
        let mut bytes = [0_u8; 16];
        getrandom::fill(&mut bytes).expect("the system has random numbers");
        bytes[6] = bytes[6] & 0x0F | 0x40;
        bytes[8] = bytes[8] & 0x3F | 0x80;
        let digits: String = bytes.iter().map(|byte| format!("{byte:02X}")).collect();
        Self(format!("{}-{}-{}-{}-{}", &digits[..8], &digits[8..12], &digits[12..16], &digits[16..20], &digits[20..]))
    }
}

impl TryFrom<String> for Id {
    type Error = &'static str;

    /// An id becomes the name of a folder, so it must not hold anything else than one.
    fn try_from(text: String) -> Result<Self, Self::Error> {
        let is_id = !text.is_empty() && text.chars().all(|letter| letter.is_ascii_hexdigit() || letter == '-');
        if is_id { Ok(Self(text)) } else { Err("not an id") }
    }
}

impl From<Id> for String {
    fn from(id: Id) -> Self {
        id.0
    }
}

impl fmt::Display for Id {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}
