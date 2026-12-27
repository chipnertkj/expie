//! Term trees for layout benchmarks.
//!
//! Each function lowers a tree sized by `n`.

use expie_elab::{PassCx, trait_prelude::*};
use expie_layout::{LayoutHost, term_prelude::*};

/// Context used to lower a layout profile.
pub type ProfileCx<'id, 'host, 'pass> = PassCx<'id, 'host, 'pass, LayoutHost, !, !>;

/// Function that builds a term tree and lowers it, used by a named layout
/// profile.
pub type ProfileLowerFn = fn(usize, &mut ProfileCx<'_, '_, '_>);

/// Array of `n` frames.
pub fn array(n: usize, cx: &mut ProfileCx<'_, '_, '_>) {
    let children = Vec::from_fn(n, |_| frame(10, 10));
    frame(1000, 1000)
        .child(Array::horizontal().gap(2).child(children))
        .lower(cx);
}

/// `n` frames inside of a single frame.
pub fn frames(n: usize, cx: &mut ProfileCx<'_, '_, '_>) {
    let children = Vec::from_fn(n, |_| frame(10, 10));
    frame(1000, 1000).child(children).lower(cx);
}

/// `n` flex rows, each with a fit track and two grow tracks.
pub fn flex_rows(n: usize, cx: &mut ProfileCx<'_, '_, '_>) {
    let rows = Vec::from_fn(n, |_| {
        frame(400, 20).child(Flex::horizontal().items(|items| {
            items.fit(frame(80, 20));
            items.grow(align().child(frame(10, 10)));
            items.grow_by(2., align().child(frame(10, 10)));
        }))
    });
    frame(1000, 1000).child(rows).lower(cx);
}

/// Chain of `n` nested [`Align`] terms, which fill their parent.
pub fn deep_fill(n: usize, cx: &mut ProfileCx<'_, '_, '_>) {
    let mut nested = frame(10, 10).erase();
    for _ in 0..n {
        nested = align().child(nested).erase();
    }
    frame(1000, 1000).child(nested).lower(cx);
}

/// Chain of `n` nested [`Margin`] terms, which hug two children each.
pub fn deep_hug(n: usize, cx: &mut ProfileCx<'_, '_, '_>) {
    let mut nested = frame(10, 10).erase();
    for _ in 0..n {
        nested = Margin::uniform(1).child((frame(10, 10), nested)).erase();
    }
    nested.lower(cx);
}

/// A named profile and its problem sizes.
type Profile = (&'static str, &'static [usize], ProfileLowerFn);

/// Problem sizes for trees that grow in width.
const WIDE: &[usize] = &[256, 1024];

/// Problem sizes for trees that grow in depth.
///
/// Lowering is recursive, so larger trees could overflow the stack.
const DEEP: &[usize] = &[64, 256];

/// Named profiles used by the Criterion harness.
#[must_use]
pub fn profiles() -> &'static [Profile] {
    &[
        ("array", WIDE, array),
        ("frames", WIDE, frames),
        ("flex_rows", WIDE, flex_rows),
        ("deep_fill", DEEP, deep_fill),
        ("deep_hug", DEEP, deep_hug),
    ]
}
