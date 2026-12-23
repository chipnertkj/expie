//! Finding handlers in the pass that is currently shown.

use expie_elab::StableId;
use expie_input::{Areas, Event, event::Handler};

use crate::{MouseBinding, MouseButton, binding::ButtonEvent};

/// Effects of a pass, some of which are a [`MouseBinding`].
pub(crate) trait Bindings<'a, E: 'static>: Copy {
    /// Iterate over all mouse bindings, starting with the last one.
    fn latest(self) -> impl Iterator<Item = &'a MouseBinding<E>>;
}

impl<'a, E, B> Bindings<'a, E> for &'a [B]
where
    E: 'static,
    &'a MouseBinding<E>: TryFrom<&'a B>,
{
    fn latest(self) -> impl Iterator<Item = &'a MouseBinding<E>> {
        self.iter().rev().filter_map(|b| b.try_into().ok())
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
        areas.into_iter().find_map(|area| {
            let handlers = self.bindings.latest().filter_map(Ev::button_handler);
            let mut handlers = handlers.filter(|(pressed, _)| *pressed == button);
            let (_, handler) = handlers.find(|(_, handler)| handler.area() == area)?;
            Some(handler)
        })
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
        areas.into_iter().find_map(|area| {
            let mut handlers = self.bindings.latest().filter_map(Ev::handler);
            handlers.find(|handler| handler.area() == area)
        })
    }

    /// Get the drag threshold of an area, if it has its own.
    pub(crate) fn drag_threshold<E: 'static>(&self, area: StableId) -> Option<f64>
    where
        B: Bindings<'a, E>,
    {
        self.bindings.latest().find_map(|binding| match binding {
            MouseBinding::DragThreshold { area: id, distance } if *id == area => Some(*distance),
            _ => None,
        })
    }
}
