//! Verify which areas are hovered.

mod common;

use std::cell::RefCell;

use common::TestHost;
use expie_elab::{NoEffects, Term, term_prelude::*, trait_prelude::*};
use expie_input::term_prelude::*;
use expie_layout::term_prelude::*;
use expie_mouse::term_prelude::*;
use expie_paint::term_prelude::*;

/// Names of hovered areas, in the order they were built.
type Hovered = RefCell<Vec<&'static str>>;

/// Lower a tree in a new pass, and get its areas.
macro_rules! build {
    ($host:expr, $term:expr $(,)?) => {
        $host.scope(|mut pass, mut effects: NoEffects| {
            pass.cx(&mut effects, |mut cx| $term.lower(&mut cx));
            let (areas, _) = pass.finalize(effects);
            areas
        })
    };
}

/// Create an area with a size and other contents, which records if it is
/// hovered.
fn named<'id, C: Term<'id, TestHost, !, !>>(
    hovered: &Hovered,
    name: &'static str,
    [width, height]: [i32; 2],
    contents: C,
) -> impl Term<'id, TestHost, !, !> {
    frame(width, height).child(area().contents(move |state: MouseState| {
        if state.hovered {
            hovered.borrow_mut().push(name);
        }
        contents
    }))
}

/// Get the names of areas hovered in the next pass, after moving the mouse to
/// `position`.
macro_rules! hovered_at {
    ($position:expr, |$names:ident| $term:expr) => {{
        let (mut host, names) = (TestHost::default(), Hovered::default());
        let $names = &names;
        let areas = build!(host, $term);
        assert_eq!(names.take(), [""; 0]);
        let position: (f64, f64) = $position;
        host.mouse.move_to(&areas, Some(position.into()));
        let areas = build!(host, $term);
        assert!(!host.mouse.update(&areas));
        names.take()
    }};
}

#[test]
fn hovers_the_top_area_and_areas_around_it() {
    macro_rules! at {
        ($x:expr, $y:expr) => {
            hovered_at!(($x, $y), |names| frame(240, 120).child((
                named(names, "covered", [240, 120], ()),
                named(
                    names,
                    "outer",
                    [100, 100],
                    named(names, "inner", [40, 20], ())
                ),
            )))
        };
    }
    assert_eq!(at!(10., 10.), ["outer", "inner"]);
    assert_eq!(at!(60., 60.), ["outer"]);
    assert_eq!(at!(200., 60.), ["covered"]);
    assert_eq!(at!(300., 60.), [""; 0]);
}

#[test]
fn areas_respond_only_where_they_are_visible() {
    macro_rules! at {
        ($x:expr, $y:expr) => {
            hovered_at!(($x, $y), |names| frame(100, 100).child((
                named(names, "below", [100, 100], ()),
                area()
                    .contents(|state: MouseState| {
                        if state.hovered {
                            names.borrow_mut().push("round");
                        }
                    })
                    .shape(rounded(50)),
                frame(20, 20).child(clip(full()).child(named(names, "clipped", [100, 20], ()))),
            )))
        };
    }
    assert_eq!(at!(50., 50.), ["round"]);
    assert_eq!(at!(98., 98.), ["below"]);
    assert_eq!(at!(10., 10.), ["clipped"]);
    assert_eq!(at!(50., 10.), ["round"]);
}

/// Create an area below an optional box of the same size.
fn below_optional<'id>(names: &Hovered, shown: bool) -> impl Term<'id, TestHost, !, !> {
    let optional = shown.then(|| frame(100, 50));
    Array::vertical().child((optional, named(names, "below", [100, 50], ())))
}

#[test]
fn updates_when_an_area_moves_under_the_pointer() {
    let (mut host, names) = (TestHost::default(), Hovered::default());
    let areas = build!(host, below_optional(&names, true));
    assert!(!host.mouse.move_to(&areas, Some((10., 10.).into())));
    let areas = build!(host, below_optional(&names, false));
    assert_eq!(names.take(), [""; 0]);
    assert!(host.mouse.update(&areas));
    let areas = build!(host, below_optional(&names, false));
    assert_eq!(names.take(), ["below"]);
    assert!(!host.mouse.update(&areas));
    assert!(host.mouse.move_to(&areas, None));
}

/// Create areas identified by their names.
fn list<'id>(names: &Hovered, order: [&'static str; 2]) -> impl Term<'id, TestHost, !, !> {
    let area = |name| named(names, name, [100, 50], ());
    Array::vertical().child(each(order, |name| *name, area))
}

#[test]
fn keyed_areas_stay_hovered_when_reordered() {
    let (mut host, names) = (TestHost::default(), Hovered::default());
    let areas = build!(host, list(&names, ["a", "b"]));
    assert!(host.mouse.move_to(&areas, Some((10., 10.).into())));
    let areas = build!(host, list(&names, ["b", "a"]));
    assert_eq!(names.take(), ["a"]);
    // The mouse is now over the other item.
    assert!(host.mouse.update(&areas));
}
