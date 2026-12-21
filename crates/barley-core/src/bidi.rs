//! Mixed-direction text. Blitz does not isolate inline `dir` spans, so text
//! that may run in the other direction is wrapped in Unicode isolates
//! (FSI … PDI), which Blitz and browsers both honour.

pub const FSI: char = '\u{2068}';
pub const RLI: char = '\u{2067}';
pub const LRI: char = '\u{2066}';
pub const PDI: char = '\u{2069}';

/// True if the first strong directional character is right-to-left
/// (Hebrew, Aramaic, Syriac, Arabic and related blocks).
pub fn is_rtl(s: &str) -> bool {
    for c in s.chars() {
        let u = c as u32;
        if (0x0590..=0x08FF).contains(&u) || (0xFB1D..=0xFDFF).contains(&u) || (0xFE70..=0xFEFF).contains(&u) {
            return true;
        }
        if c.is_alphabetic() {
            return false;
        }
    }
    false
}

/// Wrap `s` so its direction can't disturb the surrounding text.
pub fn isolate(s: &str) -> String {
    let open = if is_rtl(s) { RLI } else { FSI };
    format!("{open}{s}{PDI}")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn direction() {
        assert!(is_rtl("אֱלֹהִים"));
        assert!(is_rtl("  ׃ אבג"));
        assert!(!is_rtl("λόγος"));
        assert!(!is_rtl("12 God"));
        assert_eq!(isolate("אב"), "\u{2067}אב\u{2069}");
    }
}
