//! Events sent to areas, and their handlers.

use std::marker::PhantomData;

use expie_elab::{EffectDialect, Host, PassCx, StableId};

use crate::{AreaPart, Areas};

/// Function that turns an event of type `Ev`, sent to an area, into an effect.
#[derive(derive_more::Debug)]
pub struct Handler<Ev, E> {
    /// The area that the handler is attached to.
    area: StableId,
    /// The function to call.
    #[debug(skip)]
    call: Box<dyn Fn(&Ev) -> E>,
}

impl<Ev: 'static, E: 'static> Handler<Ev, E> {
    /// Create a handler for events sent to `area`.
    #[must_use = "constructor"]
    pub fn new(area: StableId, call: impl Fn(&Ev) -> E + 'static) -> Self {
        let call = Box::new(call);
        Self { area, call }
    }

    /// Change the type of effect using `map`.
    ///
    /// Used to implement [`EffectDialect::map_effect`].
    #[must_use = "conversion"]
    pub fn map<New: 'static>(self, map: impl Fn(E) -> New + 'static) -> Handler<Ev, New> {
        let Self { area, call } = self;
        Handler::new(area, move |event| map(call(event)))
    }

    /// Get the area that the handler is attached to.
    #[must_use = "getter"]
    pub const fn area(&self) -> StableId {
        self.area
    }

    /// Get the effect of an event.
    #[must_use = "getter"]
    pub fn call(&self, event: &Ev) -> E {
        (self.call)(event)
    }
}

impl<Ev: Event, E: 'static> Handler<Ev, E> {
    /// Find the handler attached to `area` among the effects of a pass.
    ///
    /// If the area has several handlers of the same event, the last one is
    /// returned. Use [`Areas::send`] to also try the areas around it.
    pub fn find<'a, B>(bindings: &'a [B], area: StableId) -> Option<&'a Self>
    where
        &'a Ev::Binding<E>: TryFrom<&'a B>,
    {
        let mut handlers = bindings.iter().rev().filter_map(|binding| {
            let binding: &Ev::Binding<E> = binding.try_into().ok()?;
            Ev::handler(binding)
        });
        handlers.find(|handler| handler.area == area)
    }
}

/// Event that can be sent to an area.
///
/// The crate that defines an event also defines a [`Self::Binding`], which
/// holds handlers for any of its events. An app combines the bindings of all
/// crates it uses into a single [`EffectDialect::Binding`]. It should implement
/// [`From`] for each of them, and [`TryFrom`] to get back a reference.
///
/// # Examples
///
/// A crate for hardware controllers could send an event when a dial is turned:
///
/// ```
/// use expie_input::{Event, event::Handler};
///
/// /// Number of steps that a dial was turned by.
/// struct Turn(i32);
///
/// /// Handler of any event from this crate.
/// enum ControllerBinding<E> {
///     Turn(Handler<Turn, E>),
/// }
///
/// impl Event for Turn {
///     type Binding<E: 'static> = ControllerBinding<E>;
///
///     fn bind<E: 'static>(handler: Handler<Self, E>) -> Self::Binding<E> {
///         ControllerBinding::Turn(handler)
///     }
///
///     fn handler<E: 'static>(binding: &Self::Binding<E>) -> Option<&Handler<Self, E>> {
///         let ControllerBinding::Turn(handler) = binding;
///         Some(handler)
///     }
/// }
/// ```
///
/// Areas can then use `.on(|Turn(steps): &Turn| Msg::Volume(*steps))`.
pub trait Event: Sized + 'static {
    /// Holds a handler of this event, or of another event from the same crate.
    type Binding<E: 'static>: 'static;

    /// Wrap the handler created by a call to [`Area::on`].
    ///
    /// [`Area::on`]: crate::term::Area::on
    fn bind<E: 'static>(handler: Handler<Self, E>) -> Self::Binding<E>;

    /// Get the handler, unless it handles a different event.
    fn handler<E: 'static>(binding: &Self::Binding<E>) -> Option<&Handler<Self, E>>;
}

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

impl Areas {
    /// Send an event to an area, and return the effect of its handler.
    ///
    /// Areas that do not handle the event pass it on to the area around them.
    /// The `bindings` are the effects of the pass that these areas come from.
    /// If an area has several handlers of the same event, the last one is
    /// called.
    pub fn send<'a, Ev, E, B>(&self, bindings: &'a [B], area: StableId, event: &Ev) -> Option<E>
    where
        Ev: Event,
        E: 'static,
        &'a Ev::Binding<E>: TryFrom<&'a B>,
    {
        let mut areas = self.outwards(area);
        let handler = areas.find_map(|area| Handler::find(bindings, area))?;
        Some(handler.call(event))
    }
}
