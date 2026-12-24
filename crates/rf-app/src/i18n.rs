//! The interface language. The tables, `t!` and the language setting live in the rf-i18n crate (split out of rf-app on
//! 2026-12-20); this module adds what only rf-app can do: handing the translation function to rf-win and rf-archive.

pub use rf_i18n::*;

/// Sets the UI language (see [`rf_i18n::set`]). The shared crates' own texts (errors of file operations and archives) go through
/// the same translations (issue 1225); rf-i18n reaches rf-core itself, and rf-win and rf-archive are handed the function here.
pub fn set(lang: Lang) {
    rf_win::tr::set_translator(t);
    rf_archive::tr::set_translator(t);
    rf_i18n::set(lang);
    // Arabic, Hebrew and Persian read from the right: every window is laid out mirrored (rf-gpui's `set_layout_rtl`), but for the
    // Dock's islands, which keep theirs (`Window::keep_left_to_right`). The windows are drawn again by the settings change.
    gpui::set_layout_rtl(lang.resolve().is_rtl());
}

/// 2330750 → "2.330.750" (Turkish) / "2,330,750".
pub(crate) fn count(n: u64) -> String {
    let sep = if t("1.000 dosya").starts_with("1.000") { '.' } else { ',' };
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(sep);
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod count_tests {
    #[test]
    fn counts_get_separators() {
        let c = super::count(2_330_750);
        assert!(c == "2.330.750" || c == "2,330,750", "{c}");
        assert_eq!(super::count(999), "999");
    }
}
