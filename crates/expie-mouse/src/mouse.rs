//! The mouse of a window.

use std::time::Duration;

use expie_elab::StableId;
use expie_input::{Areas, Modifiers, event::Handler};
use expie_paint::kurbo::Point;

use crate::{
    MouseBinding, MouseSettings,
    event::{MouseButton, MouseWheel, WheelDelta},
    input::{MouseInput, MouseInputKind},
    press::{LastPress, Press},
    shown::{Bindings, Shown},
};

/// The mouse of a window, kept by an app between passes.
///
/// The host puts a clone into the store of each pass, where [`MouseState`]
/// reads it. An app passes all input to [`Self::handle`], and calls
/// [`Self::drag`] before each pass.
///
/// The layout of a new pass may place a different area under the mouse. Call
/// [`Self::update`] before showing the pass, and repeat the pass once if the
/// state has changed.
///
/// [`MouseState`]: crate::area::MouseState
#[derive(Debug, Clone, Default)]
pub struct Mouse {
    /// Can be changed at any time, for example when the window moves to a
    /// monitor with a different scale.
    pub settings: MouseSettings,
    /// Modifier keys to include in events.
    modifiers: Modifiers,
    /// Time of the last input, relative to any fixed point in time.
    time: Duration,
    /// Position of the mouse, if it is inside of the window.
    position: Option<Point>,
    /// The area under the mouse, followed by all areas around it.
    hovered: Vec<StableId>,
    /// Buttons that are held, in the order they were pressed.
    presses: Vec<Press>,
    /// The last press, unless it became a drag.
    last_press: Option<LastPress>,
}

impl Mouse {
    /// Create a mouse that is outside of the window.
    #[must_use = "constructor"]
    pub fn new(settings: MouseSettings) -> Self {
        Self {
            settings,
            ..Self::default()
        }
    }

    /// Check if the mouse is over an area, or over another area inside of it.
    #[must_use = "getter"]
    pub fn is_hovered(&self, area: StableId) -> bool {
        self.hovered.contains(&area)
    }

    /// Check if the main button was pressed on an area, or on another area
    /// inside of it, and is still held.
    #[must_use = "getter"]
    pub fn is_pressed(&self, area: StableId) -> bool {
        let mut presses = self.presses.iter();
        presses.any(|press| press.button == MouseButton::Main && press.areas.contains(&area))
    }

    /// Check if an area is handling a drag.
    #[must_use = "getter"]
    pub fn is_dragged(&self, area: StableId) -> bool {
        let mut presses = self.presses.iter();
        presses.any(|press| press.dragged == Some(area))
    }

    /// Update the state to match a different set of `areas`.
    ///
    /// Returns `true` if this changes the state of any area.
    pub fn update(&mut self, areas: &Areas) -> bool {
        let top = self.position.and_then(|position| areas.at(position));
        let hovered = top.map(|area| areas.outwards(area).collect());
        let previous = std::mem::replace(&mut self.hovered, hovered.unwrap_or_default());
        previous != self.hovered
    }

    /// Update the mouse, and send the resulting events.
    ///
    /// Uses the areas and effects of the pass that is currently shown. Movement
    /// during a drag is only sent by [`Self::drag`], which should be called
    /// before building the next pass.
    pub fn handle<'a, E, B>(
        &mut self,
        input: MouseInput,
        areas: &'a Areas,
        bindings: &'a [B],
    ) -> MouseResponse<E>
    where
        E: 'static,
        &'a MouseBinding<E>: TryFrom<&'a B>,
    {
        let shown = Shown { areas, bindings };
        let MouseInput {
            kind,
            modifiers,
            time,
        } = input;
        self.modifiers = modifiers;
        self.time = time;
        // Everything past this point uses scene units.
        let (effects, redraw) = match kind.scale(1. / areas.scale()) {
            MouseInputKind::Move(position) => {
                let changed = self.move_to(areas, Some(position));
                (Vec::new(), changed || !self.presses.is_empty())
            }
            MouseInputKind::Leave => (Vec::new(), self.move_to(areas, None)),
            MouseInputKind::Press(button, position) => {
                self.move_to(areas, Some(position));
                let effect = self.press(button, position, shown);
                (Vec::from_iter(effect), true)
            }
            MouseInputKind::Release(button, position) => {
                self.move_to(areas, Some(position));
                (self.release(button, shown), true)
            }
            MouseInputKind::Wheel(delta, position) => {
                let changed = self.move_to(areas, Some(position));
                let effect = self.wheel(delta, position, shown);
                let redraw = changed || effect.is_some();
                (Vec::from_iter(effect), redraw)
            }
            MouseInputKind::Cancel => (self.cancel(shown), true),
        };
        MouseResponse { effects, redraw }
    }

    /// Continue a drag, if a button is held and the mouse has moved.
    ///
    /// Returns the effect of the [`MouseDrag`], given the effects of the pass
    /// that is currently shown. It includes all movement since the previous
    /// call, so calling this once per frame is enough.
    ///
    /// The drag is handled by the innermost of the pressed areas that has a
    /// handler for it. It starts once the mouse has moved by the
    /// [`MouseDragThreshold`] of that area, or
    /// [`MouseSettings::drag_threshold`]. Any other buttons that are held can
    /// no longer cause a [`MouseClick`].
    ///
    /// [`MouseClick`]: crate::event::MouseClick
    /// [`MouseDrag`]: crate::event::MouseDrag
    /// [`MouseDragThreshold`]: crate::area::MouseDragThreshold
    pub fn drag<'a, E, B>(&mut self, areas: &'a Areas, bindings: &'a [B]) -> Option<E>
    where
        E: 'static,
        &'a MouseBinding<E>: TryFrom<&'a B>,
    {
        let shown = Shown { areas, bindings };
        let (settings, modifiers) = (self.settings, self.modifiers);
        let mut presses = self.presses.iter_mut();
        let (button, effect) = presses.find_map(|press| {
            let effect = press.drag(shown, settings, modifiers, false)?;
            Some((press.button, effect))
        })?;
        self.begin_drag(button);
        Some(effect)
    }

    /// Release buttons that are held on areas missing from the `next` pass.
    ///
    /// Areas can disappear while they are pressed, for example when an app
    /// removes a fader. This ends their drag and sends their [`MouseRelease`]
    /// while the handlers still exist, so call this method before replacing the
    /// pass that is currently shown. Returns the effects of the handlers that
    /// were called.
    ///
    /// [`MouseRelease`]: crate::event::MouseRelease
    pub fn release_missing<'a, E, B>(
        &mut self,
        areas: &'a Areas,
        bindings: &'a [B],
        next: &Areas,
    ) -> Vec<E>
    where
        E: 'static,
        &'a MouseBinding<E>: TryFrom<&'a B>,
    {
        let shown = Shown { areas, bindings };
        self.cancel_if(shown, |press| {
            let mut handled_by = press.handled_by(shown);
            handled_by.any(|area| next.rect(area).is_none())
        })
    }

    /// Prevent other buttons from doing anything until they are released.
    fn begin_drag(&mut self, button: MouseButton) {
        for press in &mut self.presses {
            press.ignored = press.button != button;
        }
        self.last_press = None;
    }

    /// Move the mouse to `position`, or outside of the window if it is
    /// [`None`].
    ///
    /// Returns `true` if this changes the state of any area.
    fn move_to(&mut self, areas: &Areas, position: Option<Point>) -> bool {
        self.position = position;
        if let Some(position) = position {
            for press in &mut self.presses {
                press.position = position;
            }
        }
        self.update(areas)
    }

    /// Press a button at `start`, unless it is already held.
    ///
    /// Does nothing during a drag.
    fn press<'a, E, B>(
        &mut self,
        button: MouseButton,
        start: Point,
        shown: Shown<'a, B>,
    ) -> Option<E>
    where
        E: 'static,
        B: Bindings<'a, E>,
    {
        let mut presses = self.presses.iter();
        if presses.any(|press| press.dragged.is_some() || press.button == button) {
            return None;
        }
        let (time, settings) = (self.time, self.settings);
        let last = self.last_press;
        let second = last.is_some_and(|last| last.is_followed_by(button, start, time, settings));
        self.last_press = Some(LastPress {
            button,
            start,
            time,
            second,
        });
        let press = Press::new(button, self.hovered.clone(), start, second);
        let effect = press.begin(shown, self.modifiers);
        self.presses.push(press);
        effect
    }

    /// Release a button.
    fn release<'a, E, B>(&mut self, button: MouseButton, shown: Shown<'a, B>) -> Vec<E>
    where
        E: 'static,
        B: Bindings<'a, E>,
    {
        let mut presses = self.presses.iter();
        let Some(index) = presses.position(|press| press.button == button) else {
            return Vec::new();
        };
        let mut press = self.presses.remove(index);
        let last = press.drag(shown, self.settings, self.modifiers, true);
        let result = if press.dragged.is_some() {
            self.begin_drag(button);
            last
        } else {
            press.click(shown, &self.hovered, self.modifiers)
        };
        let end = press.end(shown, self.modifiers);
        result.into_iter().chain(end).collect()
    }

    /// Release all buttons without a click.
    fn cancel<'a, E, B>(&mut self, shown: Shown<'a, B>) -> Vec<E>
    where
        E: 'static,
        B: Bindings<'a, E>,
    {
        self.cancel_if(shown, |_| true)
    }

    /// Release buttons without a click, if their press matches `condition`.
    fn cancel_if<'a, E, B>(
        &mut self,
        shown: Shown<'a, B>,
        condition: impl Fn(&Press) -> bool,
    ) -> Vec<E>
    where
        E: 'static,
        B: Bindings<'a, E>,
    {
        let (settings, modifiers) = (self.settings, self.modifiers);
        let canceled = self.presses.extract_if(.., |press| condition(press));
        let effects = canceled.flat_map(|mut press| {
            let dragged = press.dragged.is_some();
            let last = dragged.then(|| press.drag(shown, settings, modifiers, true));
            let end = press.end(shown, modifiers);
            last.flatten().into_iter().chain(end)
        });
        effects.collect()
    }

    /// Turn the mouse wheel at `position`.
    fn wheel<'a, E, B>(&self, delta: WheelDelta, position: Point, shown: Shown<'a, B>) -> Option<E>
    where
        E: 'static,
        B: Bindings<'a, E>,
    {
        let handler: &Handler<MouseWheel, E> = shown.handler(self.hovered.iter().copied())?;
        Some(handler.call(&MouseWheel {
            area: shown.areas.rect(handler.area())?,
            position,
            delta,
            modifiers: self.modifiers,
        }))
    }
}

/// What an app should do after [`Mouse::handle`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct MouseResponse<E> {
    /// Effects to apply to the state of the app, in this order.
    pub effects: Vec<E>,
    /// Whether a new pass is needed, either to show a different state of areas
    /// or to continue a drag.
    pub redraw: bool,
}
