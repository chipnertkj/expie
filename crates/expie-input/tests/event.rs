//! Verify how events reach their handlers.

mod common;

use common::TestHost;
use expie_elab::{EffectDialect, Effects, Term, trait_prelude::*};
use expie_input::{
    event::{Event, Handler},
    term_prelude::*,
};
use expie_layout::term_prelude::*;

/// Define an event the way a separate crate would.
macro_rules! define_event {
    ($event:ident, $binding:ident) => {
        #[doc = concat!("Binding of the [`", stringify!($event), "`] event.")]
        struct $binding<E>(Handler<$event, E>);

        impl Event for $event {
            type Binding<E: 'static> = $binding<E>;

            fn bind<E: 'static>(handler: Handler<Self, E>) -> Self::Binding<E> {
                $binding(handler)
            }

            fn handler<E: 'static>(binding: &Self::Binding<E>) -> Option<&Handler<Self, E>> {
                let $binding(handler) = binding;
                Some(handler)
            }
        }
    };
}

/// Event with a value.
struct Turn(i32);

/// Event without a value.
struct Tap;

define_event!(Turn, TurnBinding);
define_event!(Tap, TapBinding);

/// Handlers of both events.
#[derive(derive_more::From, derive_more::TryInto)]
#[try_into(ref)]
enum TestBinding<E> {
    /// Handler of [`Turn`].
    Turn(TurnBinding<E>),
    /// Handler of [`Tap`].
    Tap(TapBinding<E>),
}

/// Dialect that supports both events.
struct TestDialect;

impl EffectDialect for TestDialect {
    type Binding<E> = TestBinding<E>;

    fn map_effect<Old, New, F>(binding: Self::Binding<Old>, map: F) -> Self::Binding<New>
    where
        Old: 'static,
        New: 'static,
        F: Clone + Fn(Old) -> New + 'static,
    {
        match binding {
            TestBinding::Turn(TurnBinding(handler)) => TurnBinding(handler.map(map)).into(),
            TestBinding::Tap(TapBinding(handler)) => TapBinding(handler.map(map)).into(),
        }
    }
}

/// Message of a [`knob`].
#[derive(Debug, PartialEq)]
enum KnobMsg {
    /// The value has changed.
    Change(i32),
}

/// Message of the whole tree.
#[derive(Debug, PartialEq)]
enum Msg {
    /// Message of one of the knobs.
    Knob(usize, KnobMsg),
    /// The panel around the knobs was tapped.
    Panel,
}

/// Area with messages of its own.
fn knob<'id>() -> impl Term<'id, TestHost, TestDialect, KnobMsg> {
    let contents = area().on(|_: &Turn| KnobMsg::Change(0));
    frame(50, 50).child(
        area()
            .contents(|()| contents)
            .on(|_: &Turn| KnobMsg::Change(-1))
            .on(|Turn(value): &Turn| KnobMsg::Change(*value)),
    )
}

#[test]
fn events_reach_the_closest_area_that_handles_them() {
    let host = TestHost;
    let (areas, bindings) = host.scope(|mut pass, mut effects: Effects<TestDialect, Msg>| {
        let knobs = [0, 1].map(|index| knob().map_effect(move |msg| Msg::Knob(index, msg)));
        let panel = area()
            .contents(|()| Array::horizontal().child(knobs))
            .on(|_: &Tap| Msg::Panel);
        pass.cx(&mut effects, |mut cx| {
            frame(200, 50).child(panel).lower(&mut cx);
        });
        let (areas, effects) = pass.finalize(effects);
        (areas, effects.into_vec())
    });
    let at = |x| areas.at((x, 10.).into()).expect("area");
    let outer = |x| areas.outwards(at(x)).nth(1).expect("outer area");
    let turn = |area| areas.send(&bindings, area, &Turn(7));
    assert_eq!(turn(at(60.)), Some(Msg::Knob(1, KnobMsg::Change(0))));
    assert_eq!(turn(outer(60.)), Some(Msg::Knob(1, KnobMsg::Change(7))));
    assert_eq!(turn(outer(10.)), Some(Msg::Knob(0, KnobMsg::Change(7))));
    assert_eq!(turn(at(150.)), None);
    assert_eq!(areas.send(&bindings, at(60.), &Tap), Some(Msg::Panel));
}
