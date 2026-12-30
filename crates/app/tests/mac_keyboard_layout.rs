//! macOS answers keyboard-layout questions on the main thread only: elsewhere older versions end the
//! process. The normal test runner never uses the main thread, so this test has its own `main`
//! (`harness = false`).

fn main() {
    #[cfg(target_os = "macos")]
    mac::run();
}

#[cfg(target_os = "macos")]
mod mac {
    use app_lib::keyboard_layout::{KeyboardLayout, KeyboardShape, LayoutSource, mac_layout_by_id, system_char_key};

    pub fn run() {
        char_key_finds_printable_keys_of_the_system_layout();
        layouts_by_id_have_the_right_labels_without_switching();
        println!("mac keyboard layouts: ok");
    }

    fn label<'a>(layout: &'a KeyboardLayout, code: &str) -> Option<(&'a str, &'a str)> {
        layout.keys.iter().find(|k| k.code == code).map(|k| (k.label.as_str(), k.shifted.as_str()))
    }

    fn char_key_finds_printable_keys_of_the_system_layout() {
        for ch in ['a', 'z', '1', ','] {
            assert!(system_char_key(ch).is_some(), "no physical key for {ch}");
        }
        // Letters follow the printed sign on a QWERTZ layout too: both y and z exist.
        assert!(system_char_key('y').is_some() && system_char_key('z').is_some());
    }

    fn layouts_by_id_have_the_right_labels_without_switching() {
        let de = mac_layout_by_id("com.apple.keylayout.ABC-QWERTZ").expect("ABC-QWERTZ installed");
        assert_eq!(de.source, LayoutSource::System);
        match de.shape {
            KeyboardShape::Iso => {
                assert_eq!(de.keys[0].code, "IntlBackslash", "Mac ISO top-left key code");
                assert_eq!(de.keys[37].code, "Backquote", "Mac ISO key beside Shift");
                assert_eq!(label(&de, "IntlBackslash"), Some(("^", "°")));
            }
            KeyboardShape::Ansi => {
                assert_eq!(de.keys[0].code, "Backquote", "Mac ANSI top-left key code");
                assert_eq!(label(&de, "IntlBackslash"), None);
            }
            KeyboardShape::Jis => {}
        }
        assert_eq!(label(&de, "Backquote"), Some(("<", ">")));
        assert_eq!(label(&de, "KeyZ"), Some(("y", "Y")));
        assert_eq!(label(&de, "KeyY"), Some(("z", "Z")));
        assert_eq!(label(&de, "BracketLeft"), Some(("ü", "Ü")));
        assert_eq!(label(&de, "Digit6"), Some(("6", "&")));
        assert_eq!(label(&de, "Equal"), Some(("´", "`")));

        let us = mac_layout_by_id("com.apple.keylayout.US").expect("US installed");
        assert_eq!(label(&us, "KeyY"), Some(("y", "Y")));
        assert_eq!(label(&us, "KeyZ"), Some(("z", "Z")));
        assert_eq!(label(&us, "Digit1"), Some(("1", "!")));
        assert_eq!(label(&us, "Minus"), Some(("-", "_")));
        assert_eq!(label(&us, "BracketLeft"), Some(("[", "{")));

        let fr = mac_layout_by_id("com.apple.keylayout.French").expect("French installed");
        assert_eq!(label(&fr, "KeyQ"), Some(("a", "A")));
        assert_eq!(label(&fr, "KeyA"), Some(("q", "Q")));
        assert_eq!(label(&fr, "KeyW"), Some(("z", "Z")));
        assert_eq!(label(&fr, "KeyZ"), Some(("w", "W")));
        assert_eq!(label(&fr, "Digit1"), Some(("&", "1")));
        assert_eq!(label(&fr, "Digit2"), Some(("é", "2")));
    }
}
