//! Verify that views can be shared by apps with different kits.

use expie_elab::{Effects, trait_prelude::*};
use expie_input::term_prelude::*;
use expie_layout::term_prelude::*;
use expie_mouse::{Mouse, MouseBinding, term_prelude::*};
use expie_paint::kurbo::Point;
use expie_text::term_prelude::*;
use expie_ui::{AllInputs, Kit, UiDialect, UiHost, View};

/// View for all kits that have a mouse.
fn button<'id, K>(label: &'static str) -> impl View<'id, i32, K>
where
    K: Kit<Binding<i32>: From<MouseBinding<i32>>>,
    K::Store<'id>: AsRef<Mouse>,
{
    let label = move |_: MouseState| text(label);
    frame(40, 20).child(area().contents(label).on_mouse_click(1))
}

#[test]
fn views_can_be_used_with_different_kits() {
    let host = UiHost::<AllInputs>::default();
    let frame = host.scope(|mut pass, mut effects: Effects<UiDialect, _>| {
        pass.cx(&mut effects, |mut cx| button("Reset").lower(&mut cx));
        pass.finalize(effects)
    });
    let frame = frame.expect("frame");
    assert!(frame.areas.at(Point::new(39., 19.)).is_some());
    assert_eq!(frame.bindings.len(), 1);
}
