//! The default window icon.

use vnce_window::vnce_icon;

#[test]
fn the_vnce_icon_comes_in_two_sizes() {
    for (asked, side) in [(16, 16), (24, 16), (32, 48), (256, 48)] {
        let icon = vnce_icon(asked);
        assert_eq!((icon.width(), icon.height()), (side, side), "{asked}");
        // Round corners: the corner is clear, the middle of the badge is opaque.
        assert_eq!(icon.get(0, 0).map(|p| p.a), Some(0));
        assert_eq!(icon.get(side / 2, side / 2).map(|p| p.a), Some(255));
    }
}
