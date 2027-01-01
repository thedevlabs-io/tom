/// Words that the user replaced in a text. Tom can remember them for the next time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Correction {
    pub mistake: String,
    pub correction: String,
    /// Whether the correction is at the start of a sentence, where every word has a capital.
    pub starts_sentence: bool,
}

struct Word<'a> {
    text: &'a str,
    starts_sentence: bool,
}

/// More words than this are a new sentence, not a misheard word.
const LONGEST: usize = 3;
const QUOTES_AND_BRACKETS: &str = "\"'“”‘’„«»()[]{}–—…";
const SENTENCE_SIGNS: &str = ".,;:!?";

/// The replaced words in a text that the user edited. Words that were only added or removed teach nothing.
pub fn corrections(old: &str, new: &str) -> Vec<Correction> {
    let (before, after) = (words(old), words(new));
    let mut corrections = Vec::new();
    let (mut first, mut second) = (0, 0);
    let mut stayed = unchanged(&before, &after);
    stayed.push((before.len(), after.len()));
    for (old_index, new_index) in stayed {
        let (mistake, correction) = (&before[first..old_index], &after[second..new_index]);
        if (1..=LONGEST).contains(&mistake.len()) && (1..=LONGEST).contains(&correction.len()) {
            let starts_sentence = correction[0].starts_sentence;
            corrections.push(Correction { mistake: joined(mistake), correction: joined(correction), starts_sentence });
        }
        (first, second) = (old_index + 1, new_index + 1);
    }
    corrections
}

fn joined(words: &[Word<'_>]) -> String {
    words.iter().map(|word| word.text).collect::<Vec<_>>().join(" ")
}

/// The places of the words that stayed, in both texts.
fn unchanged(first: &[Word<'_>], second: &[Word<'_>]) -> Vec<(usize, usize)> {
    let mut lengths = vec![vec![0_usize; second.len() + 1]; first.len() + 1];
    for (i, one) in first.iter().enumerate().rev() {
        for (j, other) in second.iter().enumerate().rev() {
            lengths[i][j] = if one.text == other.text {
                lengths[i + 1][j + 1] + 1
            } else {
                lengths[i + 1][j].max(lengths[i][j + 1])
            };
        }
    }
    let mut places = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < first.len() && j < second.len() {
        if first[i].text == second[j].text {
            places.push((i, j));
            (i, j) = (i + 1, j + 1);
        } else if lengths[i + 1][j] >= lengths[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    places
}

/// Without the punctuation around them. Other signs belong to the word, as in "C#" and ".NET".
fn words(text: &str) -> Vec<Word<'_>> {
    let mut starts_sentence = true;
    let mut words = Vec::new();
    for part in text.split_whitespace() {
        let word = part
            .trim_start_matches(|sign| QUOTES_AND_BRACKETS.contains(sign))
            .trim_end_matches(|sign| QUOTES_AND_BRACKETS.contains(sign) || SENTENCE_SIGNS.contains(sign));
        if word.contains(char::is_alphanumeric) {
            words.push(Word { text: word, starts_sentence });
        }
        starts_sentence = part.contains(['.', '?', '!']) && !part.ends_with(char::is_alphabetic);
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn learns_from_an_edit() {
        let cases: [(&str, &str, &[&str]); 7] = [
            ("I realise it midweed.", "I realise it midweek.", &["midweed > midweek"]),
            (
                "Ask car thick about the post bugs.",
                "Ask Karthik about the Postbox.",
                &["car thick > Karthik", "post bugs > Postbox"],
            ),
            (
                "We use see sharp with dot net and “post bugs”.",
                "We use C# with .NET and “Postbox”.",
                &["see sharp > C#", "dot net > .NET", "post bugs > Postbox"],
            ),
            ("We are ready", "We are nearly ready.", &[]),
            ("We are really ready.", "We are ready.", &[]),
            ("Same words.", "Same words!", &[]),
            ("It was all wrong from the start.", "Please call me back after lunch.", &[]),
        ];
        for (old, new, found) in cases {
            let changes: Vec<String> =
                corrections(old, new).iter().map(|c| format!("{} > {}", c.mistake, c.correction)).collect();
            assert_eq!(changes, found);
        }
    }

    #[test]
    fn knows_where_a_sentence_starts() {
        for (old, new, starts) in [
            ("It is done and we can ship.", "It is done. We can ship.", true),
            ("post box is new.", "Postbox is new.", true),
            ("Ask car thick about it.", "Ask Karthik about it.", false),
            ("Version 2.5 of post box.", "Version 2.5 of Postbox.", false),
        ] {
            assert_eq!(corrections(old, new)[0].starts_sentence, starts, "{new}");
        }
    }
}
