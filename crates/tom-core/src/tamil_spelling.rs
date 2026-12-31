//! Spells one Tamil word in English letters, by sound. Tamil has a single letter for each of k/g, ch/s/j, t/d, th/dh and
//! p/b, and the letters around it decide which sound it makes.

pub(crate) const VOWEL_REMOVER: char = '\u{0BCD}';
/// ஃ turns the next p into f, and j into z.
pub(crate) const F_MAKER: char = 'ஃ';

/// A consonant, a vowel, or a consonant with its vowel.
struct Letter {
    consonant: Option<char>,
    vowel: Option<&'static str>,
}

impl Letter {
    fn is_bare_consonant(&self) -> bool {
        self.vowel.is_none()
    }
}

pub(crate) fn english(word: &str) -> String {
    let letters = letters(word);
    (0..letters.len()).map(|index| consonant_at(index, &letters) + vowel_at(index, &letters)).collect()
}

fn letters(word: &str) -> Vec<Letter> {
    let mut letters: Vec<Letter> = Vec::new();
    for scalar in word.chars() {
        if let Some(vowel) = vowel(scalar) {
            letters.push(Letter { consonant: None, vowel: Some(vowel) });
            continue;
        }
        let sign = vowel_sign(scalar);
        match letters.last_mut() {
            Some(last) if sign.is_some() || scalar == VOWEL_REMOVER => last.vowel = sign,
            _ => letters.push(Letter { consonant: Some(scalar), vowel: (scalar != F_MAKER).then_some("a") }),
        }
    }
    letters
}

// Consonants

fn consonant_at(index: usize, letters: &[Letter]) -> String {
    let Some(consonant) = letters[index].consonant else { return String::new() };
    let previous = index.checked_sub(1).map(|index| &letters[index]);
    let bare_before = previous.filter(|letter| letter.is_bare_consonant()).and_then(|letter| letter.consonant);
    if letters[index].is_bare_consonant() {
        return bare_consonant(consonant, previous, bare_before, letters.get(index + 1)).to_owned();
    }
    if bare_before == Some(consonant) {
        let follows_consonant = index > 1 && letters[index - 2].is_bare_consonant();
        return doubled(consonant, follows_consonant);
    }
    if previous.is_none() {
        return at_start(consonant).or(plain(consonant)).unwrap_or_default().to_owned();
    }
    sound_after(bare_before, consonant).to_owned()
}

fn bare_consonant(
    consonant: char,
    previous: Option<&Letter>,
    bare_before: Option<char>,
    next: Option<&Letter>,
) -> &'static str {
    // A doubled consonant is spelled where its second half stands.
    if next.is_some_and(|next| next.consonant == Some(consonant)) {
        return "";
    }
    if bare_before == Some(F_MAKER) {
        return after_f_maker(consonant).or(hard(consonant)).or(plain(consonant)).unwrap_or_default();
    }
    if consonant == 'ய' && previous.is_some_and(|previous| previous.vowel.is_some()) {
        return "i";
    }
    if consonant == 'ங' && next.is_some_and(|next| next.consonant == Some('க') && !next.is_bare_consonant()) {
        return "n";
    }
    hard(consonant).or(plain(consonant)).unwrap_or_default()
}

fn doubled(consonant: char, follows_consonant: bool) -> String {
    match consonant {
        'ச' => "ch".to_owned(),
        'த' => "th".to_owned(),
        'ற' => "tr".to_owned(),
        _ => {
            let single = hard(consonant).or(plain(consonant)).unwrap_or_default();
            single.repeat(if follows_consonant { 1 } else { 2 })
        }
    }
}

fn sound_after(bare: Option<char>, consonant: char) -> &'static str {
    match (bare, consonant) {
        (Some(F_MAKER), _) => after_f_maker(consonant).or(soft(consonant)).or(plain(consonant)),
        (Some('ஞ'), 'ச') => Some("j"),
        (Some('ன'), 'ற') => Some("dr"),
        (Some('ன'), 'க') => Some("k"),
        (Some(bare), _) if hard(bare).is_some() || ("ஸஷ".contains(bare) && consonant != 'ச') => {
            hard(consonant).or(plain(consonant))
        }
        _ => soft(consonant).or(plain(consonant)),
    }
    .unwrap_or_default()
}

fn after_f_maker(consonant: char) -> Option<&'static str> {
    match consonant {
        'ப' => Some("f"),
        'ஜ' => Some("z"),
        _ => None,
    }
}

fn at_start(consonant: char) -> Option<&'static str> {
    Some(match consonant {
        'க' => "k",
        'ச' => "s",
        'ட' => "t",
        'த' => "th",
        'ப' => "p",
        'ஞ' => "ny",
        _ => return None,
    })
}

fn hard(consonant: char) -> Option<&'static str> {
    Some(match consonant {
        'க' => "k",
        'ச' => "ch",
        'ட' => "t",
        'த' => "th",
        'ப' => "p",
        'ற' => "r",
        _ => return None,
    })
}

fn soft(consonant: char) -> Option<&'static str> {
    Some(match consonant {
        'க' => "g",
        'ச' => "s",
        'ட' => "d",
        'த' => "dh",
        'ப' => "b",
        'ற' => "r",
        _ => return None,
    })
}

fn plain(consonant: char) -> Option<&'static str> {
    Some(match consonant {
        'ங' => "ng",
        'ஞ' | 'ண' | 'ந' | 'ன' => "n",
        'ம' => "m",
        'ய' => "y",
        'ர' => "r",
        'ல' | 'ள' => "l",
        'வ' => "v",
        'ழ' => "zh",
        'ஜ' => "j",
        'ஷ' | 'ஶ' => "sh",
        'ஸ' => "s",
        'ஹ' => "h",
        _ => return None,
    })
}

// Vowels

/// A long "aa" at the end of a longer word is usually typed as one "a": "அம்மா" is "amma", but "வா" is "vaa".
fn vowel_at(index: usize, letters: &[Letter]) -> &'static str {
    let vowel = letters[index].vowel.unwrap_or_default();
    let is_last = index == letters.len() - 1;
    let is_only_vowel = letters[..index].iter().all(|letter| letter.vowel.is_none());
    if vowel == "aa" && is_last && !is_only_vowel { "a" } else { vowel }
}

fn vowel(scalar: char) -> Option<&'static str> {
    Some(match scalar {
        'அ' => "a",
        'ஆ' => "aa",
        'இ' => "i",
        'ஈ' => "ee",
        'உ' => "u",
        'ஊ' => "oo",
        'எ' => "e",
        'ஏ' => "ye",
        'ஐ' => "ai",
        'ஒ' | 'ஓ' => "o",
        'ஔ' => "au",
        _ => return None,
    })
}

fn vowel_sign(scalar: char) -> Option<&'static str> {
    Some(match scalar {
        '\u{0BBE}' => "aa",
        '\u{0BBF}' => "i",
        '\u{0BC0}' => "ee",
        '\u{0BC1}' => "u",
        '\u{0BC2}' => "oo",
        '\u{0BC6}' | '\u{0BC7}' => "e",
        '\u{0BC8}' => "ai",
        '\u{0BCA}' | '\u{0BCB}' => "o",
        '\u{0BCC}' => "au",
        _ => return None,
    })
}
