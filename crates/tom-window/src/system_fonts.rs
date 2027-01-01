//! Finds a typeface of the system for letters that Tom's own don't have, such as Tamil ones in a name.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use egui::epaint::text::{FallbackRequest, FontData, FontInsert};
use memmap2::Mmap;
use ttf_parser::Face;

/// Parts of the names of typefaces that suit Geist. The first ones are the best.
const SUITABLE: [&str; 10] = [
    "sfns",
    "notosans",
    "nirmala",
    "sangammn",
    "segoeui",
    "helveticaneue",
    "pingfang",
    "msyh",
    "dejavusans",
    "arialunicode",
];
/// Parts of the names of those that don't.
const UNSUITABLE: [&str; 8] = ["bold", "italic", "black", "light", "thin", "serif", "mono", "emoji"];

/// Apple's typeface for letters that no other one has. All of them look the same in it.
const PLACEHOLDERS: &str = "LastResort";

/// Asked once for every letter that is missing.
pub fn find(request: &FallbackRequest<'_>) -> Option<FontInsert> {
    let letter = request.cluster.chars().next().filter(|letter| !letter.is_control())?;
    let mut files: Vec<(usize, PathBuf)> = folders()
        .iter()
        .flat_map(|folder| files_in(folder))
        .filter(|file| !file.to_string_lossy().contains(PLACEHOLDERS))
        .map(|file| (rank(&file), file))
        .collect();
    files.sort();
    let (file, index, font) = files.into_iter().find_map(|(_, file)| {
        let font = mapped(&file)?;
        let index = face_with(&font, letter)?;
        Some((file, index, font))
    })?;
    Some(FontInsert::new(&file.to_string_lossy(), FontData::from_blob(Arc::new(font), index), Vec::new()))
}

/// Some of these files have 60 MB. The system keeps in memory only what is looked at, and can take it back at any time.
fn mapped(file: &Path) -> Option<Mmap> {
    // SAFETY: only an update of the system changes its typefaces, and that puts new files in their place.
    unsafe { Mmap::map(&File::open(file).ok()?) }.ok()
}

fn face_with(font: &[u8], letter: char) -> Option<u32> {
    let count = ttf_parser::fonts_in_collection(font).unwrap_or(1);
    // A letter without an outline, such as an emoji that is a picture, can't be drawn.
    let has_letter = |face: Face| {
        let glyph = face.glyph_index(letter)?;
        face.glyph_bounding_box(glyph)
    };
    (0..count).find(|&index| Face::parse(font, index).ok().and_then(has_letter).is_some())
}

fn rank(file: &Path) -> usize {
    let name = file.file_stem().unwrap_or_default().to_string_lossy().to_lowercase().replace([' ', '-', '_'], "");
    let place = SUITABLE.iter().position(|part| name.contains(part)).unwrap_or(SUITABLE.len());
    place + if UNSUITABLE.iter().any(|part| name.contains(part)) { SUITABLE.len() + 1 } else { 0 }
}

fn files_in(folder: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files.extend(files_in(&path));
        } else if path.extension().is_some_and(|kind| ["ttf", "ttc", "otf", "otc"].iter().any(|known| kind == *known)) {
            files.push(path);
        }
    }
    files
}

fn folders() -> Vec<PathBuf> {
    if cfg!(target_os = "macos") {
        return vec!["/System/Library/Fonts".into(), "/Library/Fonts".into()];
    }
    let from = |variable: &str, folder: &str| std::env::var_os(variable).map(|start| PathBuf::from(start).join(folder));
    if cfg!(windows) {
        return from("SystemRoot", "Fonts")
            .into_iter()
            .chain(from("LOCALAPPDATA", "Microsoft/Windows/Fonts"))
            .collect();
    }
    let own = [from("HOME", ".local/share/fonts"), from("HOME", ".fonts")].into_iter().flatten();
    ["/usr/share/fonts", "/usr/local/share/fonts"].map(PathBuf::from).into_iter().chain(own).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_typefaces_that_suit_the_window() {
        let order = [
            "NotoSansTamil-Regular.ttf",
            "Tamil Sangam MN.ttc",
            "Random.ttf",
            "NotoSansTamil-Bold.ttf",
            "Fancy Bold.ttf",
        ];
        let ranks = order.map(|name| rank(Path::new(name)));
        assert!(ranks.is_sorted(), "{ranks:?}");
    }

    #[test]
    fn finds_tamil_letters_on_a_mac() {
        if cfg!(target_os = "macos") {
            let files = folders().iter().flat_map(|folder| files_in(folder)).collect::<Vec<_>>();
            assert!(files.iter().filter_map(|file| mapped(file)).any(|font| face_with(&font, 'த').is_some()));
        }
    }
}
