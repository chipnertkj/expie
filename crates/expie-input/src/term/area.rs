//! Interactive area [`Term`].

use std::panic::Location;

use expie_elab::{EffectDialect, Host, PassCx, Term};
use expie_paint::{
    PaintPass,
    shape::{Full, Shape, full},
};

mod contents;
mod on;
mod part;
mod state;

use self::{contents::Contents, on::On};
pub use self::{part::AreaPart, state::ReadState};
use crate::{InputStore, event::Event};

/// Interactive area [`Term`].
#[derive(Debug, Clone)]
pub struct Area<C = (), S = Full, P = ()> {
    /// Term inside of the area, set using [`Self::contents`].
    pub contents: C,
    /// The shape that responds to input.
    pub shape: S,
    /// Settings added using [`Self::with`].
    pub parts: P,
    /// Source location of this occurrence.
    pub location: &'static Location<'static>,
}

/// Build an [`Area`] that can receive input.
///
/// # Area
/// An input [`Term`] that covers the area of the layout term that surrounds it,
/// or a different [shape](Area::shape) within it. It responds only where it is
/// visible, which excludes parts that are clipped or covered by another area.
///
/// The contents are laid out as if they were placed directly in the surrounding
/// term.
#[must_use = "constructor"]
#[track_caller]
pub const fn area() -> Area {
    Area {
        contents: (),
        shape: full(),
        parts: (),
        location: Location::caller(),
    }
}

impl<S, P> Area<(), S, P> {
    /// Set the contents, which can depend on the state of the area.
    ///
    /// The type of the argument decides which state is read, for example to
    /// highlight a button under the mouse. Several types can be combined into a
    /// tuple, in any order. Use `|()|` for contents that are always the same.
    #[must_use = "builder"]
    pub fn contents<R, T, F>(self, build: F) -> Area<Contents<R, F>, S, P>
    where
        F: FnOnce(R) -> T,
    {
        let Self {
            contents: (),
            shape,
            parts,
            location,
        } = self;
        Area {
            contents: Contents::new(build),
            shape,
            parts,
            location,
        }
    }
}

impl<C, P> Area<C, Full, P> {
    /// Respond to input only inside of `shape`.
    #[must_use = "builder"]
    pub fn shape<S>(self, shape: S) -> Area<C, S, P> {
        let Self {
            contents,
            shape: _,
            parts,
            location,
        } = self;
        Area {
            contents,
            shape,
            parts,
            location,
        }
    }
}

impl<C, S, P> Area<C, S, P> {
    /// Add a setting defined by another crate, see [`AreaPart`].
    #[must_use = "builder"]
    pub fn with<N>(self, part: N) -> Area<C, S, (P, N)> {
        let Self {
            contents,
            shape,
            parts,
            location,
        } = self;
        Area {
            contents,
            shape,
            parts: (parts, part),
            location,
        }
    }

    /// Handle events of type `Ev` by turning them into an effect.
    ///
    /// The type is decided by the argument of `handler`. The handler is kept
    /// after the pass, so it has to own the data it uses.
    #[must_use = "builder"]
    pub fn on<Ev, E, G>(self, handler: G) -> Area<C, S, (P, On<Ev, G>)>
    where
        Ev: Event,
        G: Fn(&Ev) -> E + 'static,
    {
        self.with(On::new(handler))
    }
}

impl<'id, H, D, E, C, S, P> Term<'id, H, D, E> for Area<C, S, P>
where
    H: Host,
    for<'a, 'b> PassCx<'id, 'a, 'b, H, D, E>: PaintPass<'id>,
    H::Store<'id>: AsMut<InputStore>,
    C: Term<'id, H, D, E>,
    S: Shape<'id>,
    P: AreaPart<'id, H, D, E>,
{
    fn lower(self, cx: &mut PassCx<'id, '_, '_, H, D, E>)
    where
        D: EffectDialect,
    {
        let Self {
            contents,
            shape,
            parts,
            location,
        } = self;
        let (node, id) = (cx.target_node(), cx.stable_id());
        cx.push_region(node, id, shape, location);
        let outer = cx.store_mut().as_mut().begin_area(id);
        parts.attach(id, cx);
        // An area can be the only child of another one, so its contents need a
        // place of their own.
        let place = cx.place().child(0);
        cx.with_place(place, |cx| contents.lower(cx));
        cx.store_mut().as_mut().end_area(outer);
    }
}
