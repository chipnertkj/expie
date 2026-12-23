//! Handling events of an area.

use std::marker::PhantomData;

use expie_elab::{EffectDialect, Host, PassCx, StableId};

use crate::{
    area::AreaPart,
    event::{Event, Handler},
};

/// [`AreaPart`] that handles an event, created by [`Area::on`].
///
/// [`Area::on`]: crate::term::Area::on
#[derive(derive_more::Debug, Clone)]
pub struct On<Ev, F> {
    /// The function to call with the event.
    #[debug(skip)]
    call: F,
    /// The type of event to handle.
    event: PhantomData<fn(&Ev)>,
}

impl<Ev, F> On<Ev, F> {
    /// Create the part added by a single call to [`Area::on`].
    ///
    /// [`Area::on`]: crate::term::Area::on
    pub(crate) const fn new(call: F) -> Self {
        let event = PhantomData;
        Self { call, event }
    }
}

impl<'id, H, D, E, Ev, F> AreaPart<'id, H, D, E> for On<Ev, F>
where
    D: EffectDialect,
    D::Binding<E>: From<Ev::Binding<E>>,
    E: 'static,
    Ev: Event,
    F: Fn(&Ev) -> E + 'static,
{
    fn attach(self, area: StableId, cx: &mut PassCx<'id, '_, '_, H, D, E>)
    where
        H: Host,
    {
        let Self { call, event: _ } = self;
        cx.push_effect(Ev::bind(Handler::new(area, call)).into());
    }
}
