//! Verify which areas are hovered.

use std::cell::RefCell;

use expie_elab::{
    EffectDialect, Effects, Hierarchy, Host, NoEffects, PassCx, StableId, Term, term_prelude::*,
    trait_prelude::*,
};
use expie_input::{AreaPart, Areas, InputState, InputStore, ReadState, term_prelude::*};
use expie_layout::{LayoutStore, primitive::unit::SceneMetrics, term_prelude::*};
use expie_paint::{PaintStore, term_prelude::*};
use expie_solver::Tolerance;

/// Host that outputs the areas of a pass.
#[derive(Default)]
struct TestHost {
    /// State used to build the areas.
    input: InputState,
}

/// Store of the [`TestHost`].
struct TestStore<'id> {
    /// Layout part of the store.
    layout: LayoutStore<'id>,
    /// Paint part of the store.
    paint: PaintStore<'id>,
    /// Input part of the store.
    input: InputStore,
}

/// Implement access to a part of the [`TestStore`].
macro_rules! impl_store {
    ($field:ident: $part:ty) => {
        impl<'id> AsRef<$part> for TestStore<'id> {
            fn as_ref(&self) -> &$part {
                &self.$field
            }
        }

        impl<'id> AsMut<$part> for TestStore<'id> {
            fn as_mut(&mut self) -> &mut $part {
                &mut self.$field
            }
        }
    };
}

impl_store!(layout: LayoutStore<'id>);
impl_store!(paint: PaintStore<'id>);
impl_store!(input: InputStore);

impl Host for TestHost {
    type Store<'id> = TestStore<'id>;
    type Output<'id, D: EffectDialect + 'id, E: 'id> = Areas;

    fn new_store<'id>(&self) -> Self::Store<'id> {
        TestStore {
            layout: LayoutStore::new(SceneMetrics::default()),
            paint: PaintStore::default(),
            input: InputStore::new(&self.input),
        }
    }

    fn finalize_pass<'id, D: EffectDialect + 'id, E: 'id>(
        &self,
        hierarchy: Hierarchy<'id>,
        store: Self::Store<'id>,
        _effects: Effects<D, E>,
    ) -> Self::Output<'id, D, E> {
        let TestStore {
            layout,
            paint,
            input,
        } = store;
        let layout = layout.solve(&hierarchy, Tolerance::default());
        let layout = layout.expect("layout");
        let regions = paint.regions(&hierarchy, &layout, SceneMetrics::default());
        input.finish(regions.expect("regions"))
    }
}

/// Names of hovered areas, in the order they were built.
type Hovered = RefCell<Vec<&'static str>>;

/// Lower a tree in a new pass, and get its areas.
macro_rules! build {
    ($host:expr, $term:expr $(,)?) => {
        $host.scope(|mut pass, mut effects: NoEffects| {
            pass.cx(&mut effects, |mut cx| $term.lower(&mut cx));
            pass.finalize(effects)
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
    frame(width, height).child(area(move |state| {
        if state.hovered {
            hovered.borrow_mut().push(name);
        }
        contents
    }))
}

/// Get the names of areas hovered in the next pass, after moving the pointer to
/// `position`.
macro_rules! hovered_at {
    ($position:expr, |$names:ident| $term:expr) => {{
        let (mut host, names) = (TestHost::default(), Hovered::default());
        let $names = &names;
        let areas = build!(host, $term);
        assert_eq!(names.take(), [""; 0]);
        let position: (f64, f64) = $position;
        host.input.move_pointer(&areas, Some(position.into()));
        let areas = build!(host, $term);
        assert!(!host.input.update(&areas));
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
                area(|state: AreaState| {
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
    assert!(!host.input.move_pointer(&areas, Some((10., 10.).into())));
    let areas = build!(host, below_optional(&names, false));
    assert_eq!(names.take(), [""; 0]);
    assert!(host.input.update(&areas));
    let areas = build!(host, below_optional(&names, false));
    assert_eq!(names.take(), ["below"]);
    assert!(!host.input.update(&areas));
    assert!(host.input.move_pointer(&areas, None));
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
    assert!(host.input.move_pointer(&areas, Some((10., 10.).into())));
    let areas = build!(host, list(&names, ["b", "a"]));
    assert_eq!(names.take(), ["a"]);
    // The pointer is now over the other item.
    assert!(host.input.update(&areas));
}

/// State that a different crate could add.
struct Identity(StableId);

impl<S> ReadState<S> for Identity {
    fn read(_store: &S, area: StableId) -> Self {
        Self(area)
    }
}

#[test]
fn reads_several_types_of_state() {
    let ids = RefCell::new(Vec::new());
    let record = |Identity(id), state: AreaState| ids.borrow_mut().push((id, state.hovered));
    build!(
        TestHost::default(),
        frame(10, 10).child((
            area_with(|(id, state): (Identity, AreaState)| record(id, state)),
            area_with(|(state, id): (AreaState, Identity)| record(id, state)),
            area_with(|id: Identity| record(id, AreaState::default())),
        )),
    );
    let ids = ids.into_inner();
    let [(a, false), (b, false), (c, false)] = ids[..] else {
        panic!("unexpected state: {ids:?}");
    };
    assert!(a != b && b != c && a != c);
}

/// Part that records which area it is attached to.
struct Record<'a>(&'static str, &'a RefCell<Vec<(&'static str, StableId)>>);

impl<'id, H: Host, D: EffectDialect, E> AreaPart<'id, H, D, E> for Record<'_> {
    fn attach(self, area: StableId, _cx: &mut PassCx<'id, '_, '_, H, D, E>) {
        let Self(name, records) = self;
        records.borrow_mut().push((name, area));
    }
}

#[test]
fn attaches_parts_to_areas() {
    let records = RefCell::new(Vec::new());
    let areas = build!(
        TestHost::default(),
        frame(10, 10).child(
            area(|_| area(|_| ()).with(Record("inner", &records)))
                .with(Record("first", &records))
                .shape(rounded(2))
                .with(Record("second", &records))
        ),
    );
    let records = records.into_inner();
    let [("first", first), ("second", second), ("inner", inner)] = records[..] else {
        panic!("unexpected parts: {records:?}");
    };
    assert_eq!(first, second);
    assert_eq!(areas.at((5., 5.).into()), Some(inner));
    assert_eq!(areas.outwards(inner).collect::<Vec<_>>(), [inner, first]);
}
