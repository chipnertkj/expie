//! Interactive area [`Term`].

use std::{marker::PhantomData, panic::Location};

use expie_elab::{EffectDialect, Host, PassCx, Term};
use expie_paint::{
    PaintPass, Shape,
    shape::{Full, full},
};

use crate::{AreaState, InputStore, ReadState};

/// Interactive area [`Term`].
#[derive(derive_more::Debug, Clone)]
pub struct Area<R, F, S = Full> {
    /// Builds the contents of the area from its state.
    #[debug(skip)]
    pub build: F,
    /// The shape that responds to the pointer.
    pub shape: S,
    /// Source location of this occurrence.
    pub location: &'static Location<'static>,
    /// The type of state passed to [`Self::build`].
    pub state: PhantomData<fn() -> R>,
}

/// Build an [`Area`] that responds to the pointer, with contents that depend on
/// its [`AreaState`].
///
/// # Area
/// An input [`Term`] that covers the area of the layout term that surrounds it,
/// or a different [shape](Area::shape) within it. It responds only where it is
/// visible, which excludes parts that are clipped or covered by another area.
///
/// The contents are laid out as if they were placed directly in the surrounding
/// term.
///
/// See [`area_with`] for using other types of state.
#[must_use = "constructor"]
#[track_caller]
pub const fn area<T, F: FnOnce(AreaState) -> T>(build: F) -> Area<AreaState, F> {
    area_with(build)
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
        location: Location::caller(),
        state: PhantomData,
    }
}

impl<R, F> Area<R, F> {
    /// Respond to the pointer only inside of `shape`.
    #[must_use = "builder"]
    pub fn shape<S>(self, shape: S) -> Area<R, F, S> {
        let Self {
            build,
            shape: _,
            location,
            state,
        } = self;
        Area {
            build,
            shape,
            location,
            state,
        }
    }
}

impl<'id, H, D, E, R, F, T, S> Term<'id, H, D, E> for Area<R, F, S>
where
    H: Host,
    for<'a, 'b> PassCx<'id, 'a, 'b, H, D, E>: PaintPass<'id>,
    H::Store<'id>: AsMut<InputStore>,
    R: ReadState<H::Store<'id>>,
    F: FnOnce(R) -> T,
    T: Term<'id, H, D, E>,
    S: Shape<'id>,
{
    fn lower(self, cx: &mut PassCx<'id, '_, '_, H, D, E>)
    where
        D: EffectDialect,
    {
        let Self {
            build,
            shape,
            location,
            state: _,
        } = self;
        let (node, id) = (cx.target_node(), cx.stable_id());
        let state = R::read(cx.store(), id);
        cx.push_region(node, id, shape, location);
        let outer = cx.store_mut().as_mut().begin_area(id);
        // An area can be the only child of another one, so its contents need a
        // place of their own.
        let contents = cx.place().child(0);
        cx.with_place(contents, |cx| build(state).lower(cx));
        cx.store_mut().as_mut().end_area(outer);
    }
}
