//! Interactive area [`Term`].

use std::{marker::PhantomData, panic::Location};

use expie_elab::{EffectDialect, Host, PassCx, Term};
use expie_paint::{
    PaintPass,
    shape::{Full, Shape, full},
};

use crate::{
    InputStore,
    event::Event,
    term::{AreaPart, ReadState, on::On},
};

/// Interactive area [`Term`].
#[derive(derive_more::Debug, Clone)]
pub struct Area<R, F, S = Full, P = ()> {
    /// Builds the contents of the area from its state.
    #[debug(skip)]
    pub build: F,
    /// The shape that responds to input.
    pub shape: S,
    /// Settings added using [`Self::with`].
    pub parts: P,
    /// Source location of this occurrence.
    pub location: &'static Location<'static>,
    /// The type of state passed to [`Self::build`].
    pub state: PhantomData<fn() -> R>,
}

/// Build an [`Area`] around `contents`, which can receive input.
///
/// # Area
/// An input [`Term`] that covers the area of the layout term that surrounds it,
/// or a different [shape](Area::shape) within it. It responds only where it is
/// visible, which excludes parts that are clipped or covered by another area.
///
/// The contents are laid out as if they were placed directly in the surrounding
/// term.
///
/// See [`area_with`] for contents that change with input, such as a button that
/// is highlighted under the mouse.
#[must_use = "constructor"]
#[track_caller]
pub const fn area<T>(contents: T) -> Area<(), impl FnOnce(()) -> T> {
    area_with(move |()| contents)
}

/// Build an [`Area`] with contents that depend on any types of state.
///
/// The type of the argument decides which state is read. Several types can be
/// combined into a tuple, in any order.
///
/// See [`area()`] for more details.
#[must_use = "constructor"]
#[track_caller]
pub const fn area_with<R, T, F: FnOnce(R) -> T>(build: F) -> Area<R, F> {
    Area {
        build,
        shape: full(),
        parts: (),
        location: Location::caller(),
        state: PhantomData,
    }
}

impl<R, F, P> Area<R, F, Full, P> {
    /// Respond to input only inside of `shape`.
    #[must_use = "builder"]
    pub fn shape<S>(self, shape: S) -> Area<R, F, S, P> {
        let Self {
            build,
            shape: _,
            parts,
            location,
            state,
        } = self;
        Area {
            build,
            shape,
            parts,
            location,
            state,
        }
    }
}

impl<R, F, S, P> Area<R, F, S, P> {
    /// Add a setting defined by another crate, see [`AreaPart`].
    #[must_use = "builder"]
    pub fn with<N>(self, part: N) -> Area<R, F, S, (P, N)> {
        let Self {
            build,
            shape,
            parts,
            location,
            state,
        } = self;
        Area {
            build,
            shape,
            parts: (parts, part),
            location,
            state,
        }
    }

    /// Handle events of type `Ev` by turning them into an effect.
    ///
    /// The type is decided by the argument of `handler`. The handler is kept
    /// after the pass, so it has to own the data it uses.
    #[must_use = "builder"]
    pub fn on<Ev, E, G>(self, handler: G) -> Area<R, F, S, (P, On<Ev, G>)>
    where
        Ev: Event,
        G: Fn(&Ev) -> E + 'static,
    {
        self.with(On::new(handler))
    }
}

impl<'id, H, D, E, R, F, T, S, P> Term<'id, H, D, E> for Area<R, F, S, P>
where
    H: Host,
    for<'a, 'b> PassCx<'id, 'a, 'b, H, D, E>: PaintPass<'id>,
    H::Store<'id>: AsMut<InputStore>,
    R: ReadState<H::Store<'id>>,
    F: FnOnce(R) -> T,
    T: Term<'id, H, D, E>,
    S: Shape<'id>,
    P: AreaPart<'id, H, D, E>,
{
    fn lower(self, cx: &mut PassCx<'id, '_, '_, H, D, E>)
    where
        D: EffectDialect,
    {
        let Self {
            build,
            shape,
            parts,
            location,
            state: _,
        } = self;
        let (node, id) = (cx.target_node(), cx.stable_id());
        let state = R::read(cx.store(), id);
        cx.push_region(node, id, shape, location);
        let outer = cx.store_mut().as_mut().begin_area(id);
        parts.attach(id, cx);
        // An area can be the only child of another one, so its contents need a
        // place of their own.
        let contents = cx.place().child(0);
        cx.with_place(contents, |cx| build(state).lower(cx));
        cx.store_mut().as_mut().end_area(outer);
    }
}
