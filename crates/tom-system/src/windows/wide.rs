//! Windows wants texts in UTF-16 with a zero at the end.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

use windows::core::PCWSTR;

pub struct Wide(Vec<u16>);

impl Wide {
    pub fn new(text: impl AsRef<OsStr>) -> Self {
        Self(text.as_ref().encode_wide().chain([0]).collect())
    }

    pub fn pointer(&self) -> PCWSTR {
        PCWSTR(self.0.as_ptr())
    }

    /// With the zero at the end.
    pub fn units(&self) -> &[u16] {
        &self.0
    }

    pub fn bytes(&self) -> u32 {
        (self.0.len() * size_of::<u16>()) as u32
    }
}

/// Up to the first zero.
pub fn text(units: &[u16]) -> String {
    let end = units.iter().position(|&unit| unit == 0).unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
}

/// Puts a text where Windows expects one of a certain length. What doesn't fit is cut off.
pub fn fill(target: &mut [u16], text: &str) {
    let room = target.len().saturating_sub(1);
    let units = text.encode_utf16().take(room).chain([0]);
    target.iter_mut().zip(units).for_each(|(place, unit)| *place = unit);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_both_ways() {
        assert_eq!(text(Wide::new("நாளை, Tom").units()), "நாளை, Tom");
        let mut place = [1_u16; 4];
        fill(&mut place, "Tom is long");
        assert_eq!((text(&place).as_str(), place[3]), ("Tom", 0));
    }
}
