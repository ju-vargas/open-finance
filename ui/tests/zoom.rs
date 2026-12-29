//! Os passos do zoom (ZM2).

use ui::zoom::Zoom;

fn press(zoom: Zoom, keys: &str) -> u16 {
    keys.chars()
        .fold(zoom, |z, key| z.after_key(&key.to_string()))
        .percent()
}

#[test]
fn it_starts_at_the_normal_size() {
    assert_eq!(Zoom::default().percent(), 100);
}

#[test]
fn the_keys_go_up_down_and_back() {
    let start = Zoom::default();
    assert_eq!(press(start, "+"), 110);
    // Sem Shift, a mesma tecla é "=".
    assert_eq!(press(start, "=="), 125);
    assert_eq!(press(start, "-"), 90);
    assert_eq!(press(start, "+-"), 100);
    assert_eq!(press(start, "+++0"), 100);
    assert_eq!(press(start, "x"), 100);
}

#[test]
fn it_stops_at_both_ends() {
    let start = Zoom::default();
    assert_eq!(press(start, &"+".repeat(50)), 200);
    assert_eq!(press(start, &"-".repeat(50)), 50);
    assert_eq!(press(start, &format!("{}-", "+".repeat(50))), 175);
}

#[test]
fn a_saved_zoom_is_checked() {
    assert_eq!(Zoom::from_saved("125").percent(), 125);
    for bad in ["", "0", "101", "-50", "99999999", "x"] {
        assert_eq!(Zoom::from_saved(bad).percent(), 100, "{bad}");
    }
}
