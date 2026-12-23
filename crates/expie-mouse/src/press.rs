//! Presses of buttons, and the events they turn into.

use std::time::Duration;

use expie_elab::StableId;
use expie_input::{Modifiers, event::Handler};
use expie_paint::kurbo::{Point, Vec2};

use crate::{
    MouseSettings,
    binding::ButtonEvent,
    event::{MouseButton, MouseClick, MouseDoubleClick, MouseDrag, MousePress, MouseRelease},
    shown::{Bindings, Shown},
};

/// Press that can be the first one of a [`MouseDoubleClick`].
#[derive(Debug, Clone, Copy)]
pub(crate) struct LastPress {
    /// The button that was pressed.
    pub(crate) button: MouseButton,
    /// Position of the mouse when the button was pressed.
    pub(crate) start: Point,
    /// When the button was pressed.
    pub(crate) time: Duration,
    /// Whether this was already the second press.
    pub(crate) second: bool,
}

impl LastPress {
    /// Check if a press of `button` is the second one of a double click.
    pub(crate) fn is_followed_by(
        self,
        button: MouseButton,
        start: Point,
        time: Duration,
        settings: MouseSettings,
    ) -> bool {
        let passed = time.checked_sub(self.time);
        !self.second
            && self.button == button
            && passed.is_some_and(|passed| passed <= settings.double_click_time)
            && self.start.distance(start) <= settings.drag_threshold
    }
}

/// Press of a button that is still held.
#[derive(Debug, Clone)]
pub(crate) struct Press {
    /// The button that was pressed.
    pub(crate) button: MouseButton,
    /// The area that was pressed, followed by all areas around it.
    pub(crate) areas: Vec<StableId>,
    /// Position of the mouse when the button was pressed.
    start: Point,
    /// Position of the mouse in the last [`MouseDrag`], or [`Self::start`].
    last: Point,
    /// The last known position of the mouse, which is kept when it leaves the
    /// window.
    pub(crate) position: Point,
    /// The area that handles the drag, once the press has become one.
    pub(crate) dragged: Option<StableId>,
    /// Whether a drag with another button prevents this press from becoming a
    /// drag or a click.
    pub(crate) ignored: bool,
    /// Whether this is the second press of a [`MouseDoubleClick`].
    second: bool,
}

impl Press {
    /// Create the press of a button on `areas`.
    pub(crate) const fn new(
        button: MouseButton,
        areas: Vec<StableId>,
        start: Point,
        second: bool,
    ) -> Self {
        Self {
            button,
            areas,
            start,
            last: start,
            position: start,
            dragged: None,
            ignored: false,
            second,
        }
    }

    /// Find the handler of an event for the innermost of the pressed areas.
    fn handler<'a, Ev, E, B>(&self, shown: Shown<'a, B>) -> Option<&'a Handler<Ev, E>>
    where
        Ev: ButtonEvent + 'static,
        E: 'static,
        B: Bindings<'a, E>,
    {
        shown.button_handler(self.areas.iter().copied(), self.button)
    }

    /// Get the areas that handle the drag and the [`MouseRelease`] of this
    /// press.
    pub(crate) fn handled_by<'a, E, B>(
        &self,
        shown: Shown<'a, B>,
    ) -> impl Iterator<Item = StableId> + use<E, B>
    where
        E: 'static,
        B: Bindings<'a, E>,
    {
        let release: Option<&Handler<MouseRelease, E>> = self.handler(shown);
        self.dragged.into_iter().chain(release.map(Handler::area))
    }

    /// Get the effect of a [`MousePress`].
    pub(crate) fn begin<'a, E, B>(&self, shown: Shown<'a, B>, modifiers: Modifiers) -> Option<E>
    where
        E: 'static,
        B: Bindings<'a, E>,
    {
        let handler = self.handler(shown)?;
        Some(handler.call(&MousePress {
            area: shown.areas.rect(handler.area())?,
            position: self.start,
            modifiers,
        }))
    }

    /// Get the effect of a [`MouseRelease`].
    pub(crate) fn end<'a, E, B>(&self, shown: Shown<'a, B>, modifiers: Modifiers) -> Option<E>
    where
        E: 'static,
        B: Bindings<'a, E>,
    {
        let handler = self.handler(shown)?;
        Some(handler.call(&MouseRelease {
            area: shown.areas.rect(handler.area())?,
            position: self.position,
            modifiers,
        }))
    }

    /// Get the effect of a [`MouseClick`] or [`MouseDoubleClick`] on the
    /// innermost area that is both pressed and `hovered`.
    pub(crate) fn click<'a, E, B>(
        &self,
        shown: Shown<'a, B>,
        hovered: &[StableId],
        modifiers: Modifiers,
    ) -> Option<E>
    where
        E: 'static,
        B: Bindings<'a, E>,
    {
        if self.ignored {
            return None;
        }
        let position = self.position;
        let area = hovered.iter().find(|area| self.areas.contains(area))?;
        shown.areas.outwards(*area).find_map(|area| {
            let double = self.second.then(|| {
                let handler = shown.button_handler([area], self.button)?;
                Some(handler.call(&MouseDoubleClick {
                    area: shown.areas.rect(handler.area())?,
                    position,
                    modifiers,
                }))
            });
            double.flatten().or_else(|| {
                let handler = shown.button_handler([area], self.button)?;
                Some(handler.call(&MouseClick {
                    area: shown.areas.rect(handler.area())?,
                    position,
                    modifiers,
                }))
            })
        })
    }

    /// Start or continue a drag, and end it if this is the `last` event.
    pub(crate) fn drag<'a, E, B>(
        &mut self,
        shown: Shown<'a, B>,
        settings: MouseSettings,
        modifiers: Modifiers,
        last: bool,
    ) -> Option<E>
    where
        E: 'static,
        B: Bindings<'a, E>,
    {
        let (start, position) = (self.start, self.position);
        let delta = position - self.last;
        let first = self.dragged.is_none();
        if self.ignored || (delta == Vec2::ZERO && (first || !last)) {
            return None;
        }
        let handler: &Handler<MouseDrag, E> = if let Some(area) = self.dragged {
            shown.button_handler([area], self.button)?
        } else {
            let handler = self.handler(shown)?;
            let threshold = shown.drag_threshold(handler.area());
            if start.distance(position) < threshold.unwrap_or(settings.drag_threshold) {
                return None;
            }
            handler
        };
        self.dragged = Some(handler.area());
        self.last = position;
        Some(handler.call(&MouseDrag {
            area: shown.areas.rect(handler.area())?,
            start,
            position,
            delta,
            first,
            last,
            modifiers,
        }))
    }
}
