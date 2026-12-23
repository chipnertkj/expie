//! Finding handlers in the pass that is currently shown.

use expie_elab::StableId;
use expie_input::{
    Areas,
    event::{Event, Handler},
};

use crate::{MouseBinding, binding::ButtonEvent, event::MouseButton};

/// Effects of a pass, some of which are a [`MouseBinding`].
pub(crate) trait Bindings<'a, E: 'static>: Copy {
    /// Iterate over all mouse bindings.
    fn mouse(self) -> impl DoubleEndedIterator<Item = &'a MouseBinding<E>> + Clone;
}

impl<'a, E, B> Bindings<'a, E> for &'a [B]
where
    E: 'static,
    &'a MouseBinding<E>: TryFrom<&'a B>,
{
    fn mouse(self) -> impl DoubleEndedIterator<Item = &'a MouseBinding<E>> + Clone {
        self.iter().filter_map(|binding| binding.try_into().ok())
    }
}

/// The pass that is currently shown.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Shown<'a, B> {
    /// Areas of the pass.
    pub(crate) areas: &'a Areas,
    /// Effects of the pass.
    pub(crate) bindings: B,
}

impl<'a, B> Shown<'a, B> {
    /// Find the handler of an event caused by `button`.
    ///
    /// Returns the handler of the first of the `areas` that has one.
    pub(crate) fn button_handler<Ev, E>(
        &self,
        areas: impl IntoIterator<Item = StableId>,
        button: MouseButton,
    ) -> Option<&'a Handler<Ev, E>>
    where
        Ev: ButtonEvent + 'static,
        E: 'static,
        B: Bindings<'a, E>,
    {
        let handlers = self.bindings.mouse().filter_map(Ev::button_handler);
        let handlers = handlers.filter_map(move |(handled, handler)| {
            let is_handled = handled == button;
            is_handled.then_some(handler)
        });
        Handler::find(areas, &handlers)
    }

    /// Find the handler of an event.
    ///
    /// Returns the handler of the first of the `areas` that has one.
    pub(crate) fn handler<Ev, E>(
        &self,
        areas: impl IntoIterator<Item = StableId>,
    ) -> Option<&'a Handler<Ev, E>>
    where
        Ev: Event<Binding<E> = MouseBinding<E>>,
        E: 'static,
        B: Bindings<'a, E>,
    {
        Handler::find(areas, &self.bindings.mouse().filter_map(Ev::handler))
    }

    /// Get the drag threshold of an area, if it has its own.
    pub(crate) fn drag_threshold<E: 'static>(&self, area: StableId) -> Option<f64>
    where
        B: Bindings<'a, E>,
    {
        self.bindings
            .mouse()
            .rev()
            .find_map(|binding| match binding {
                MouseBinding::DragThreshold { area: id, distance } if *id == area => {
                    Some(*distance)
                }
                _ => None,
            })
    }
}
