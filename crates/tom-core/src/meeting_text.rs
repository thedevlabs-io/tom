use crate::language::Language;
use crate::meeting::{Meeting, MeetingEdit, MeetingLine, Speaker};
use crate::text::is_word_part;
use crate::vocabulary::Vocabulary;

const LONGEST_PAUSE: f64 = 5.0;
const LONGEST_PARAGRAPH: usize = 600;
/// The two sides time their words slightly differently.
const TIMING_ERROR: f64 = 0.5;
const ECHO_SHARE: f64 = 0.5;

/// What one side said without the other side coming in.
#[derive(Clone, Debug, PartialEq)]
pub struct MeetingParagraph {
    pub speaker: Speaker,
    pub start: f64,
    /// When its last sentence started.
    pub(crate) last_start: f64,
    pub(crate) end: f64,
    pub text: String,
}

impl MeetingParagraph {
    /// Whether it is still the same one, although more may have been said since.
    pub fn is_same_place(&self, other: &Self) -> bool {
        self.speaker == other.speaker && self.start == other.start
    }

    /// For example "1:02:09", since the meeting started.
    pub fn time(&self) -> String {
        clock(self.start)
    }
}

/// For example "0:07" or "1:02:09".
pub fn clock(seconds: f64) -> String {
    let seconds = seconds.max(0.0).round_ties_even() as u64;
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours == 0 { format!("{minutes}:{seconds:02}") } else { format!("{hours}:{minutes:02}:{seconds:02}") }
}

/// A sentence that Tom heard, or a text that the user wrote.
struct Part<'a> {
    speaker: Speaker,
    start: f64,
    last_start: f64,
    end: f64,
    text: &'a str,
    is_edited: bool,
}

pub fn paragraphs(
    lines: &[MeetingLine],
    edits: &[MeetingEdit],
    language: Language,
    vocabulary: &Vocabulary,
) -> Vec<MeetingParagraph> {
    let is_edited = |line: &&MeetingLine| edits.iter().any(|edit| edit.covers(line.speaker, line.start));
    let heard = without_echoes(lines).into_iter().filter(|line| !is_edited(line)).map(|line| Part {
        speaker: line.speaker,
        start: line.start,
        last_start: line.start,
        end: line.end,
        text: &line.text,
        is_edited: false,
    });
    let written = edits.iter().filter(|edit| !edit.text.is_empty()).map(|edit| Part {
        speaker: edit.speaker,
        start: edit.start,
        last_start: edit.last_start,
        end: edit.end,
        text: &edit.text,
        is_edited: true,
    });
    let mut parts: Vec<Part<'_>> = heard.chain(written).collect();
    parts.sort_by(|first, second| first.start.total_cmp(&second.start));
    let readable = |text: &str| vocabulary.corrected(&language.readable(text));
    groups(parts).iter().filter_map(|group| paragraph(group, &readable)).collect()
}

fn groups(parts: Vec<Part<'_>>) -> Vec<Vec<Part<'_>>> {
    let mut groups: Vec<Vec<Part<'_>>> = Vec::new();
    for part in parts {
        match groups.last_mut() {
            Some(group) if continues(group, &part) => group.push(part),
            _ => groups.push(vec![part]),
        }
    }
    groups
}

fn continues(group: &[Part<'_>], next: &Part<'_>) -> bool {
    group.last().is_some_and(|last| last.speaker == next.speaker && next.start - last.end < LONGEST_PAUSE)
        && group.iter().map(|part| part.text.chars().count()).sum::<usize>() < LONGEST_PARAGRAPH
}

fn paragraph(group: &[Part<'_>], readable: &impl Fn(&str) -> String) -> Option<MeetingParagraph> {
    let (first, last) = (group.first()?, group.last()?);
    // What the user wrote stays exactly as it is.
    let runs = group.chunk_by(|part, next| !part.is_edited && !next.is_edited).map(|run| {
        let text = run.iter().map(|part| part.text).collect::<Vec<_>>().join(" ");
        if run[0].is_edited { text } else { readable(&text) }
    });
    let text = runs.collect::<Vec<_>>().join(" ");
    Some(MeetingParagraph {
        speaker: last.speaker,
        start: first.start,
        last_start: last.last_start,
        end: last.end,
        text,
    })
}

/// The whole meeting as text to copy or save. `start` is when it began, in words.
pub fn plain_text(meeting: &Meeting, start: &str, paragraphs: &[MeetingParagraph]) -> String {
    let mut parts = vec![format!("{}\n{start}", meeting.title)];
    parts.extend(
        paragraphs
            .iter()
            .map(|paragraph| format!("[{}] {}: {}", paragraph.time(), paragraph.speaker.name(), paragraph.text)),
    );
    parts.join("\n\n") + "\n"
}

/// Without headphones, the microphone also hears what the computer plays. Those lines would appear twice.
fn without_echoes(lines: &[MeetingLine]) -> Vec<&MeetingLine> {
    let mut others: Vec<&MeetingLine> = lines.iter().filter(|line| line.speaker == Speaker::Others).collect();
    others.sort_by(|first, second| first.start.total_cmp(&second.start));
    lines.iter().filter(|line| line.speaker == Speaker::Others || !is_echo(line, &others)).collect()
}

fn is_echo(line: &MeetingLine, others: &[&MeetingLine]) -> bool {
    let heard = words(&line.text);
    let played: Vec<String> =
        others.iter().filter(|other| overlaps(other, line)).flat_map(|other| words(&other.text)).collect();
    !heard.is_empty()
        && shared_words(&heard, &played) as f64 >= ECHO_SHARE * heard.len() as f64
        && is_covered(line, others)
}

fn overlaps(first: &MeetingLine, second: &MeetingLine) -> bool {
    first.start - TIMING_ERROR < second.end && first.end + TIMING_ERROR > second.start
}

/// An echo comes while the others speak. A reply that repeats their words comes after, sometimes at once.
fn is_covered(line: &MeetingLine, others: &[&MeetingLine]) -> bool {
    let covered: f64 = others
        .iter()
        .map(|other| (line.end.min(other.end) - line.start.max(other.start - TIMING_ERROR)).max(0.0))
        .sum();
    covered >= 0.5 * (line.end - line.start).max(0.1)
}

/// How many words appear in both, in the same order.
fn shared_words(first: &[String], second: &[String]) -> usize {
    let mut row = vec![0; second.len() + 1];
    for word in first {
        let mut diagonal = 0;
        for (index, other) in second.iter().enumerate() {
            let above = row[index + 1];
            row[index + 1] = if word == other { diagonal + 1 } else { above.max(row[index]) };
            diagonal = above;
        }
    }
    row[second.len()]
}

fn words(text: &str) -> Vec<String> {
    let is_between = |letter: char| !is_word_part(letter) && letter != '\'';
    text.to_lowercase().split(is_between).filter(|word| !word.is_empty()).map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vocabulary::VocabularyWord;

    fn line(speaker: Speaker, start: f64, end: f64, text: &str) -> MeetingLine {
        MeetingLine { speaker, start, end, text: text.to_owned() }
    }

    fn texts(lines: &[MeetingLine]) -> Vec<String> {
        let paragraphs = paragraphs(lines, &[], Language::English, &Vocabulary::default());
        paragraphs.into_iter().map(|paragraph| format!("{}: {}", paragraph.speaker.name(), paragraph.text)).collect()
    }

    use Speaker::{Others, You};

    #[test]
    fn puts_both_sides_in_order() {
        let lines = [
            line(Others, 0.0, 2.0, "How are you?"),
            line(Others, 5.0, 7.0, "Good to hear."),
            line(Others, 7.5, 9.0, "Let us start."),
            line(You, 2.5, 4.0, "I am fine, thanks."),
        ];
        assert_eq!(
            texts(&lines),
            ["Others: How are you?", "You: I am fine, thanks.", "Others: Good to hear. Let us start."]
        );
        let paragraphs = paragraphs(&lines, &[], Language::English, &Vocabulary::default());
        assert_eq!(paragraphs.iter().map(MeetingParagraph::time).collect::<Vec<_>>(), ["0:00", "0:02", "0:05"]);
        assert_eq!(clock(3728.9), "1:02:09");
    }

    #[test]
    fn leaves_out_what_the_microphone_heard_from_the_speakers() {
        let lines = [
            line(Others, 10.0, 13.0, "The release is ready for review."),
            line(You, 10.2, 13.3, "The release ready for a review"),
            line(You, 14.0, 15.0, "Great, I will review it today."),
            line(You, 40.0, 43.0, "The release is ready for review."),
        ];
        assert_eq!(
            texts(&lines),
            [
                "Others: The release is ready for review.",
                "You: Great, I will review it today.",
                "You: The release is ready for review.",
            ]
        );
        // TinyASR often sets the end of the last word too late.
        let short = [
            line(Others, 0.0, 1.0, "Okay, thanks."),
            line(You, 0.1, 1.1, "Okay thanks."),
            line(Others, 49.87, 50.55, "of others."),
            line(You, 49.85, 51.05, "of others."),
        ];
        assert_eq!(texts(&short), ["Others: Okay, thanks.", "Others: of others."]);
    }

    #[test]
    fn keeps_replies() {
        let repeated = [
            line(Others, 0.0, 3.0, "Can we release on Wednesday after the review?"),
            line(You, 3.6, 5.5, "Yes, we can release on Wednesday."),
        ];
        assert_eq!(texts(&repeated).len(), 2);
        assert_eq!(
            texts(&[line(Others, 0.0, 2.0, "Yes or no?"), line(You, 2.1, 2.6, "No.")]),
            ["Others: Yes or no?", "You: No."]
        );
    }

    #[test]
    fn shows_what_the_user_wrote_instead() {
        let mut lines = vec![
            line(You, 0.0, 2.0, "I almost hear."),
            line(You, 2.5, 4.0, "I realise it midweed."),
            line(Others, 5.0, 6.0, "Fine."),
        ];
        let vocabulary = Vocabulary::new(vec![VocabularyWord::new("Friday", &["fry day"], false)]);
        let none = Vocabulary::default();
        let before = paragraphs(&lines, &[], Language::English, &none);
        lines.push(line(You, 6.5, 8.0, "See you fry day."));
        let edit = MeetingEdit::new(&before[0], "I am almost here. fry day it is.");
        let after = paragraphs(&lines, &[edit], Language::English, &vocabulary);
        let texts = |paragraphs: Vec<MeetingParagraph>| {
            paragraphs.into_iter().map(|paragraph| paragraph.text).collect::<Vec<_>>()
        };
        assert_eq!(texts(after), ["I am almost here. fry day it is.", "Fine.", "See you Friday."]);
        let removed = paragraphs(&lines, &[MeetingEdit::new(&before[0], "")], Language::English, &none);
        assert_eq!(texts(removed), ["Fine.", "See you fry day."]);
    }

    #[test]
    fn writes_tamil_in_english_letters() {
        let heard = [line(You, 0.0, 1.0, "நாளைக்கு client call இருக்கு.")];
        let written = paragraphs(&heard, &[], Language::Tanglish, &Vocabulary::default());
        assert_eq!(written[0].text, "Naalaikku client call irukku.");
    }
}
