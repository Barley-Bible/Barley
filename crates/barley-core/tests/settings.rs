//! Settings: defaults, kept, and a bad file reported.

use barley_core::{Font, Settings, Theme};

#[test]
fn settings_are_kept_and_checked() {
    let d = std::env::temp_dir().join(format!("barley-settings-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let path = d.join("settings.json");
    assert_eq!(Settings::load(&path).unwrap(), Settings::default(), "no file: defaults");

    let s = Settings { text_size: 130, theme: Theme::Dark, red_letters: false, line_spacing: 180, font: Font::Sans, margins: 28, keep_awake: true, paragraphs: true, upright_panes: true, beside: false, choose_verse: false, page_numbers: true, panel_width: 25, panel_height: 40, side_width: 0, reminder: Some(7 * 60 + 30) };
    s.save(&path).unwrap();
    assert_eq!(Settings::load(&path).unwrap(), s);
    assert!(std::fs::read_to_string(&path).unwrap().contains("\"theme\": \"dark\""));

    std::fs::write(&path, r#"{"theme": "system"}"#).unwrap();
    assert_eq!(Settings::load(&path).unwrap(), Settings { theme: Theme::System, ..Default::default() }, "missing fields take defaults");
    assert_eq!((Settings::default().font, Settings::default().margins), (Font::Gentium, 12), "Gentium and normal margins by default");
    assert!(Settings::default().red_letters);
    assert!(Settings::default().beside, "books and notes beside the Bibles on wide windows by default");
    for bad in [r#"{"theme": "tartan"}"#, r#"{"text_size": 7}"#, r#"{"line_spacing": 99}"#, "{", r#"{"panel_width": 95}"#, r#"{"side_width": 5}"#, r#"{"margins": 13}"#, r#"{"font": "comic"}"#] {
        std::fs::write(&path, bad).unwrap();
        assert!(Settings::load(&path).is_err(), "{bad}");
    }
    assert!(Settings { text_size: 7, ..Default::default() }.save(&path).is_err());
}
