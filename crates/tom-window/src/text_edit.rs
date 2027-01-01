use std::collections::HashSet;

use tom_core::correction::{Correction, corrections};
use tom_core::dictionary::Dictionary;

const MOST_OFFERS: usize = 3;

/// A text that the user is correcting, and what Tom could learn from it.
#[derive(Default)]
pub struct TextEdit {
    pub draft: Option<String>,
    /// Words that Tom offers to remember.
    pub offers: Vec<Correction>,
    original: String,
}

impl TextEdit {
    pub fn begin(&mut self, text: &str) {
        text.clone_into(&mut self.original);
        self.draft = Some(text.to_owned());
    }

    /// `save` returns whether it worked. Otherwise the text stays open, so that nothing is lost.
    pub fn finish(&mut self, save: impl FnOnce(&str) -> bool) {
        let Some(text) = self.draft.as_ref().map(|draft| draft.trim().to_owned()) else { return };
        if text == self.original {
            return self.cancel();
        }
        if save(&text) {
            self.draft = None;
            self.update_offers(corrections(&self.original, &text));
        }
    }

    /// Saves what the user typed before something else takes its place. Returns whether nothing is open any more. An empty
    /// text would delete the original, and that takes a click on Save.
    pub fn leave(&mut self, save: impl FnOnce(&str) -> bool) -> bool {
        if self.draft.as_ref().is_some_and(|draft| draft.trim().is_empty()) {
            self.cancel();
        } else {
            self.finish(save);
        }
        self.draft.is_none()
    }

    pub fn cancel(&mut self) {
        self.draft = None;
    }

    pub fn forget(&mut self, offer: &Correction) {
        self.offers.retain(|other| other != offer);
    }

    /// The last offers stay, because the user may go straight on to the next text. If they corrected a correction, the offer
    /// follows. For each mistake, the newest answer counts.
    fn update_offers(&mut self, changes: Vec<Correction>) {
        if changes.is_empty() {
            return;
        }
        let dictionary = Dictionary::default();
        let last: Vec<Correction> =
            std::mem::take(&mut self.offers).into_iter().map(|offer| followed(offer, &changes)).collect();
        let mut mistakes = HashSet::new();
        self.offers =
            changes.into_iter().chain(last).filter(|offer| mistakes.insert(offer.mistake.to_lowercase())).collect();
        self.offers.retain(|offer| offer.mistake != offer.correction && !dictionary.explains(offer));
        self.offers.truncate(MOST_OFFERS);
    }
}

fn followed(offer: Correction, changes: &[Correction]) -> Correction {
    match changes.iter().find(|change| change.mistake == offer.correction) {
        Some(change) => Correction { mistake: offer.mistake, ..change.clone() },
        None => offer,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offers(edit: &TextEdit) -> Vec<(&str, &str)> {
        edit.offers.iter().map(|offer| (offer.mistake.as_str(), offer.correction.as_str())).collect()
    }

    fn change(edit: &mut TextEdit, old: &str, new: &str) {
        edit.begin(old);
        edit.draft = Some(new.to_owned());
        edit.finish(|_| true);
    }

    #[test]
    fn offers_to_remember_a_misheard_name() {
        let mut edit = TextEdit::default();
        change(&mut edit, "Ask car thick about it.", "Ask Karthik about it. ");
        assert_eq!((offers(&edit), edit.draft.is_none()), (vec![("car thick", "Karthik")], true));
        change(&mut edit, "Now ask Karthik.", "Now ask Kartik.");
        assert_eq!(offers(&edit), [("Karthik", "Kartik"), ("car thick", "Kartik")]);
        let offer = edit.offers[0].clone();
        edit.forget(&offer);
        assert_eq!(offers(&edit), [("car thick", "Kartik")]);
    }

    #[test]
    fn keeps_the_text_open_when_it_cannot_be_saved() {
        let mut edit = TextEdit::default();
        edit.begin("Hello");
        edit.draft = Some("Hello there".into());
        assert!(!edit.leave(|_| false));
        assert_eq!(edit.draft.as_deref(), Some("Hello there"));
        assert!(edit.leave(|_| true));
    }

    #[test]
    fn deletes_nothing_without_a_click() {
        let mut edit = TextEdit::default();
        edit.begin("Hello");
        edit.draft = Some("  ".into());
        assert!(edit.leave(|_| panic!("an empty text must not be saved")));
        edit.begin("Hello");
        edit.finish(|_| panic!("nothing has changed"));
        assert_eq!(edit.draft, None);
    }
}
