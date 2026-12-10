//! Smoke tests for [`frame`] lowering.

use std::assert_matches;

use expie_elab::{Effects, trait_prelude::*};
use expie_layout::{
    LayoutHost,
    primitive::{AaOffset, AaSize, Aabb},
    term::frame,
};

#[test]
fn frame_absolute_size() {
    LayoutHost::default().scope(|mut pass, mut effects: Effects<!, !>| {
        pass.cx(&mut effects, |mut cx| frame(240., 120.).lower(&mut cx));
        let layout = pass.finalize(effects).expect("layout");
        let mut layout_iter = layout.iter().map(|(_, aabb)| *aabb);
        // First frame node.
        assert_matches!(
            layout_iter.next(),
            Some(Aabb {
                origin: AaOffset {
                    horizontal: 0.,
                    vertical: 0.,
                },
                size: AaSize {
                    horizontal: 240.,
                    vertical: 120.,
                },
            })
        );
        // Only one frame node in test.
        assert_matches!(layout_iter.next(), None);
    });
}
