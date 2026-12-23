//! Contents of an area.

use std::marker::PhantomData;

use expie_elab::{EffectDialect, Host, PassCx, Term};

use crate::{InputStore, term::ReadState};

/// [`Term`] created by [`Area::contents`].
///
/// [`Area::contents`]: crate::term::Area::contents
#[derive(derive_more::Debug, Clone)]
pub struct Contents<R, F> {
    /// Builds the contents from the state of the area.
    #[debug(skip)]
    build: F,
    /// The type of state passed to [`Self::build`].
    state: PhantomData<fn() -> R>,
}

impl<R, F> Contents<R, F> {
    /// Create contents that are built by a function.
    #[must_use = "constructor"]
    pub(crate) const fn new(build: F) -> Self {
        let state = PhantomData;
        Self { build, state }
    }
}

impl<'id, H, D, E, R, F, T> Term<'id, H, D, E> for Contents<R, F>
where
    H: Host,
    H::Store<'id>: AsMut<InputStore>,
    R: ReadState<H::Store<'id>>,
    F: FnOnce(R) -> T,
    T: Term<'id, H, D, E>,
{
    fn lower(self, cx: &mut PassCx<'id, '_, '_, H, D, E>)
    where
        D: EffectDialect,
    {
        let Self { build, state: _ } = self;
        let current = cx.store_mut().as_mut().current_area();
        let area = current.unwrap_or_else(|| cx.stable_id());
        build(R::read(cx.store(), area)).lower(cx);
    }
}
