//! Verify what areas pass to their contents and parts.

mod common;

use std::cell::RefCell;

use common::TestHost;
use expie_elab::{EffectDialect, Host, NoEffects, PassCx, StableId, trait_prelude::*};
use expie_input::{
    term::{AreaPart, ReadState},
    term_prelude::*,
};
use expie_layout::term_prelude::*;
use expie_paint::{kurbo::Rect, term_prelude::*};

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

/// State that a different crate could add.
struct Identity(StableId);

impl<S> ReadState<S> for Identity {
    fn read(_store: &S, area: StableId) -> Self {
        Self(area)
    }
}

/// State that is the same for every area.
struct Kind(&'static str);

impl<S> ReadState<S> for Kind {
    fn read(_store: &S, _area: StableId) -> Self {
        Self("test")
    }
}

#[test]
fn finds_the_rectangle_of_an_area() {
    let ids = RefCell::new(Vec::new());
    let record = |Identity(id): Identity| ids.borrow_mut().push(id);
    let areas = build!(
        TestHost,
        Array::horizontal().child((
            frame(30, 20).child(area().contents(record)),
            frame(40, 20).child(area().contents(record).shape(rounded(5))),
        )),
    );
    let rects = ids.into_inner().into_iter().map(|id| areas.rect(id));
    let expected = [(0., 0., 30., 20.), (30., 0., 70., 20.)];
    let expected = expected.map(|(x0, y0, x1, y1)| Some(Rect::new(x0, y0, x1, y1)));
    assert_eq!(rects.collect::<Vec<_>>(), expected);
}

#[test]
fn reads_several_types_of_state() {
    let ids = RefCell::new(Vec::new());
    let record = |Identity(id), Kind(kind)| ids.borrow_mut().push((id, kind));
    build!(
        TestHost,
        frame(10, 10).child((
            area().contents(|(id, kind): (Identity, Kind)| record(id, kind)),
            area().contents(|(kind, id): (Kind, Identity)| record(id, kind)),
            area().contents(|id: Identity| record(id, Kind("none"))),
        )),
    );
    let ids = ids.into_inner();
    let [(a, "test"), (b, "test"), (c, "none")] = ids[..] else {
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
        TestHost,
        frame(10, 10).child(
            area()
                .contents(|()| area().with(Record("inner", &records)))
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
