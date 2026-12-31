use std::io::Read;

use flate2::read::GzDecoder;

use crate::correction::Correction;

/// Sorted by their bytes, one on each line. A name or an abbreviation is only there with its capitals.
const WORDS: &[u8] = include_bytes!("../../../Resources/words.txt.gz");

/// Words like "he" are in every second sentence. Replacing them everywhere would spoil most texts.
const SHORTEST: usize = 4;
/// A name in place of one of these only makes a text clearer.
const PRONOUNS: [&str; 9] = ["they", "them", "their", "this", "that", "these", "those", "someone", "everyone"];

/// Knows ordinary English words.
pub struct Dictionary {
    words: String,
}

impl Default for Dictionary {
    fn default() -> Self {
        let mut words = String::new();
        GzDecoder::new(WORDS).read_to_string(&mut words).expect("the list comes with Tom");
        Self { words }
    }
}

impl Dictionary {
    pub fn contains(&self, text: &str) -> bool {
        let is_punctuation = |sign: char| sign.is_ascii_punctuation() && sign != '\'' || "“”‘’…–—".contains(sign);
        text.split_whitespace()
            .map(|word| word.trim_matches(is_punctuation).replace('’', "'"))
            .all(|word| self.knows(&word))
    }

    /// Whether the user only changed their mind, such as "here" for "there" or "Monday" for "Friday". Remembering that
    /// would spoil other texts. A name in place of ordinary words is something that Tom misheard.
    pub fn explains(&self, correction: &Correction) -> bool {
        if !self.contains(&correction.mistake) {
            return false;
        }
        let mistake = correction.mistake.to_lowercase();
        if mistake.chars().count() < SHORTEST || PRONOUNS.contains(&mistake.as_str()) {
            return true;
        }
        // "Will" in place of every "will" would spoil most texts too.
        if !mistake.contains(' ') && mistake == correction.correction.to_lowercase() {
            return true;
        }
        self.contains(&correction.correction) && !self.is_misheard_name(correction)
    }

    fn is_misheard_name(&self, correction: &Correction) -> bool {
        if self.is_name(&correction.mistake) || is_about_myself(&correction.correction) {
            return false;
        }
        // At the start of a sentence, the first capital says nothing.
        let ignored = usize::from(correction.starts_sentence);
        let has_new_capital = correction.correction.chars().skip(ignored).any(char::is_uppercase)
            && !correction.mistake.contains(char::is_uppercase);
        has_new_capital || self.is_name(&correction.correction)
    }

    /// The list only has a name with its capital.
    fn is_name(&self, text: &str) -> bool {
        !self.contains(&text.to_lowercase())
    }

    /// Any word can have a capital, at the start of a sentence.
    fn knows(&self, word: &str) -> bool {
        self.has_line(word) || word.starts_with(char::is_uppercase) && self.has_line(&word.to_lowercase())
    }

    fn has_line(&self, word: &str) -> bool {
        let bytes = self.words.as_bytes();
        let (mut low, mut high) = (0, bytes.len());
        while low < high {
            let middle = usize::midpoint(low, high);
            let start = bytes[..middle].iter().rposition(|&byte| byte == b'\n').map_or(0, |index| index + 1);
            let end =
                bytes[middle..].iter().position(|&byte| byte == b'\n').map_or(bytes.len(), |index| middle + index);
            match bytes[start..end].cmp(word.as_bytes()) {
                std::cmp::Ordering::Equal => return true,
                std::cmp::Ordering::Less => low = end + 1,
                std::cmp::Ordering::Greater => high = start,
            }
        }
        false
    }
}

/// "I" and "I'm" have a capital, but they aren't names.
fn is_about_myself(text: &str) -> bool {
    text.split(' ').any(|word| word == "I" || word.starts_with("I'") || word.starts_with("I’"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::correction::corrections;

    #[test]
    fn knows_ordinary_words() {
        let dictionary = Dictionary::default();
        for text in [
            "here",
            "Here",
            "Monday",
            "I don’t know.",
            "“Good morning,” they said…",
            "realise",
            "realize",
            "a",
            "zoom",
            "",
        ] {
            assert!(dictionary.contains(text), "{text}");
        }
        for text in ["midweed", "monday", "OpenBoard", "Karthik called", "zzz", "0"] {
            assert!(!dictionary.contains(text), "{text}");
        }
    }

    #[test]
    fn tells_a_misheard_name_from_a_change_of_mind() {
        let dictionary = Dictionary::default();
        let is_offered = |old: &str, new: &str| corrections(old, new).iter().any(|change| !dictionary.explains(change));
        for (old, new) in [
            ("Send it with post bugs today.", "Send it with Postbox today."),
            ("We store it in sequel now.", "We store it in SQL now."),
            ("Put it on s three now.", "Put it on S3 now."),
            ("Car thick called.", "Karthik called."),
            ("It is midweed.", "It is midweek."),
            ("We use see sharp.", "We use C#."),
        ] {
            assert!(is_offered(old, new), "{new}");
        }
        for (old, new) in [
            ("Then he called.", "Then Karthik called."),
            ("Then they called.", "Then I called."),
            ("See you Friday.", "See you Monday."),
            ("It is over there.", "It is over here."),
            ("Put it on the box.", "Put it in the box."),
            ("They said so.", "I'm sure so."),
            ("I will call you.", "I Will call you."),
            ("Note: this works.", "Note: This works."),
            ("Ask them now.", "Ask Karthik now."),
            ("Use slack for it.", "Use Slack for it."),
            ("It is done and we can ship.", "It is done. We can ship."),
            ("Could you please send it?", "Could you? Please send it."),
        ] {
            assert!(!is_offered(old, new), "{new}");
        }
    }
}
