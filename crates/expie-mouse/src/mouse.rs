//! The mouse of a window.

use std::time::Duration;

use expie_elab::StableId;
use expie_input::{Areas, Modifiers, event::Handler};
use expie_paint::kurbo::{Point, Vec2};

use crate::{
    MouseBinding, MouseButton, MouseClick, MouseDoubleClick, MouseDrag, MousePress, MouseRelease,
    MouseWheel, WheelDelta, event::find_handler, platform,
};

/// The mouse of a window, kept by an app between passes.
///
/// The host puts a clone into the store of each pass, where [`MouseState`]
/// reads it. An app updates it whenever the mouse moves, using the [`Areas`]
/// that are currently shown.
///
/// The layout of a new pass may place a different area under the mouse. Call
/// [`Self::update`] before showing the pass, and repeat the pass once if the
/// state has changed.
///
/// [`MouseState`]: crate::MouseState
#[derive(Debug, Clone, Default)]
pub struct Mouse {
    /// Can be changed at any time, for example when the window moves to a
    /// monitor with a different scale.
    pub settings: MouseSettings,
    /// Modifier keys to include in events.
    ///
    /// Should be changed whenever the window reports a different set of keys.
    pub modifiers: Modifiers,
    /// Current time, relative to any fixed point in time.
    ///
    /// Should be changed before each press, to recognize a
    /// [`MouseDoubleClick`].
    pub time: Duration,
    /// Position of the mouse, if it is inside of the window.
    position: Option<Point>,
    /// The area under the mouse, followed by all areas around it.
    hovered: Vec<StableId>,
    /// Buttons that are held, in the order they were pressed.
    presses: Vec<Press>,
    /// The last press, unless it became a drag.
    previous: Option<Previous>,
}

/// Preferences of the user or the platform.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MouseSettings {
    /// Distance that the mouse has to move from where a button was pressed
    /// for the press to become a [`MouseDrag`].
    ///
    /// Keeps a slightly unsteady press a [`MouseClick`]. Uses the same unit as
    /// positions of the mouse, so it should grow with the scale of the
    /// window if they do.
    pub drag_threshold: f64,
    /// The longest time between two presses of a [`MouseDoubleClick`].
    pub double_click_time: Duration,
}

impl Default for MouseSettings {
    fn default() -> Self {
        Self {
            drag_threshold: 4.,
            double_click_time: Duration::from_millis(500),
        }
    }
}

impl MouseSettings {
    /// Get the settings of the user, or the default ones where the system does
    /// not have them.
    #[must_use = "constructor"]
    pub fn from_system() -> Self {
        Self {
            double_click_time: platform::double_click_time(),
            ..Self::default()
        }
    }
}

/// Press that can be the first one of a [`MouseDoubleClick`].
#[derive(Debug, Clone, Copy)]
struct Previous {
    /// The button that was pressed.
    button: MouseButton,
    /// Position of the mouse when the button was pressed.
    start: Point,
    /// When the button was pressed.
    time: Duration,
    /// Whether this was already the second press.
    second: bool,
}

/// Press of a button that is still held.
#[derive(Debug, Clone)]
struct Press {
    /// The button that was pressed.
    button: MouseButton,
    /// The area that was pressed, followed by all areas around it.
    areas: Vec<StableId>,
    /// Position of the mouse when the button was pressed.
    start: Point,
    /// Position of the mouse in the last [`MouseDrag`], or [`Self::start`].
    last: Point,
    /// The last known position of the mouse, which is kept when it leaves the
    /// window.
    position: Point,
    /// The area that handles the drag, once the press has become one.
    dragged: Option<StableId>,
    /// Whether a drag with another button prevents this press from becoming a
    /// drag or a click.
    ignored: bool,
    /// Whether this is the second press of a [`MouseDoubleClick`].
    second: bool,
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

    /// Move the mouse to `position`, or outside of the window if it is
    /// [`None`].
    ///
    /// Returns `true` if this changes the state of any area.
    pub fn move_to(&mut self, areas: &Areas, position: Option<Point>) -> bool {
        self.position = position;
        if let Some(position) = position {
            for press in &mut self.presses {
                press.position = position;
            }
        }
        self.update(areas)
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

    /// Check if the mouse is over an area, or over another area inside of it.
    #[must_use = "getter"]
    pub fn is_hovered(&self, area: StableId) -> bool {
        self.hovered.contains(&area)
    }

    /// Press a button at the current position of the mouse.
    ///
    /// Does nothing during a drag, or while the mouse is outside of the window.
    ///
    /// Returns the effect of the [`MousePress`], given the effects of the pass
    /// that is currently shown.
    ///
    /// This changes the state of areas under the mouse, so a new pass is
    /// needed to show it.
    pub fn press<'a, E, B>(&mut self, button: MouseButton, bindings: &'a [B]) -> Option<E>
    where
        E: 'static,
        &'a MouseBinding<E>: TryFrom<&'a B>,
    {
        let start = self.position?;
        let mut presses = self.presses.iter();
        if presses.any(|press| press.dragged.is_some() || press.button == button) {
            return None;
        }
        let second = self.previous.is_some_and(|previous| {
            let passed = self.time.checked_sub(previous.time);
            !previous.second
                && previous.button == button
                && passed.is_some_and(|passed| passed <= self.settings.double_click_time)
                && previous.start.distance(start) <= self.settings.drag_threshold
        });
        self.previous = Some(Previous {
            button,
            start,
            time: self.time,
            second,
        });
        self.presses.push(Press {
            button,
            areas: self.hovered.clone(),
            start,
            last: start,
            position: start,
            dragged: None,
            ignored: false,
            second,
        });
        let mut hovered = self.hovered.iter();
        let handler: &Handler<MousePress, E> =
            hovered.find_map(|area| find_handler(bindings, *area, button))?;
        Some(handler.call(&MousePress {
            position: start,
            modifiers: self.modifiers,
        }))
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
    /// [`MouseDragThreshold`]: crate::MouseDragThreshold
    pub fn drag<'a, E, B>(&mut self, bindings: &'a [B]) -> Option<E>
    where
        E: 'static,
        &'a MouseBinding<E>: TryFrom<&'a B>,
    {
        let mut presses = self.presses.iter_mut().enumerate();
        let (index, effect) = presses.find_map(|(index, press)| {
            let effect = press.drag(bindings, self.settings, self.modifiers, false)?;
            Some((index, effect))
        })?;
        for (other, press) in self.presses.iter_mut().enumerate() {
            press.ignored = other != index;
        }
        self.previous = None;
        Some(effect)
    }

    /// Release a button.
    ///
    /// Returns the effect of the [last](MouseDrag::last) event of a drag, or of
    /// a [`MouseClick`] or [`MouseDoubleClick`] if the press did not become a
    /// drag, followed by the effect of the [`MouseRelease`]. Uses the areas and
    /// effects of the pass that is currently shown.
    ///
    /// This changes the state of pressed areas, so a new pass is needed to show
    /// it.
    pub fn release<'a, E, B>(
        &mut self,
        button: MouseButton,
        areas: &Areas,
        bindings: &'a [B],
    ) -> Vec<E>
    where
        E: 'static,
        &'a MouseBinding<E>: TryFrom<&'a B>,
    {
        let mut presses = self.presses.iter();
        let Some(index) = presses.position(|press| press.button == button) else {
            return Vec::new();
        };
        let mut press = self.presses.remove(index);
        let mut effects = Vec::new();
        effects.extend(press.drag(bindings, self.settings, self.modifiers, true));
        if press.dragged.is_some() {
            for other in &mut self.presses {
                other.ignored = true;
            }
            self.previous = None;
        } else if !press.ignored {
            effects.extend(self.click(&press, areas, bindings));
        }
        effects.extend(press.release(bindings, self.modifiers));
        effects
    }

    /// Get the effect of a [`MouseClick`] or [`MouseDoubleClick`], if the mouse
    /// is still over one of the areas of a `press` that has ended.
    fn click<'a, E, B>(&self, press: &Press, areas: &Areas, bindings: &'a [B]) -> Option<E>
    where
        E: 'static,
        &'a MouseBinding<E>: TryFrom<&'a B>,
    {
        let position = self.position?;
        let mut hovered = self.hovered.iter();
        let area = hovered.find(|area| press.areas.contains(area))?;
        let mut areas = areas.outwards(*area);
        areas.find_map(|area| {
            let modifiers = self.modifiers;
            if press.second
                && let Some(handler) = find_handler(bindings, area, press.button)
            {
                return Some(handler.call(&MouseDoubleClick {
                    position,
                    modifiers,
                }));
            }
            let handler: &Handler<_, E> = find_handler(bindings, area, press.button)?;
            Some(handler.call(&MouseClick {
                position,
                modifiers,
            }))
        })
    }

    /// Release all buttons without a [`MouseClick`].
    ///
    /// Used when the system takes the mouse away, so the release of a button
    /// will never be known. Returns the effect of the [last](MouseDrag::last)
    /// event if a press has become a drag, and of each [`MouseRelease`].
    ///
    /// This changes the state of pressed areas, so a new pass is needed to show
    /// it.
    pub fn cancel<'a, E, B>(&mut self, bindings: &'a [B]) -> Vec<E>
    where
        E: 'static,
        &'a MouseBinding<E>: TryFrom<&'a B>,
    {
        let mut effects = Vec::new();
        for mut press in self.presses.drain(..) {
            if press.dragged.is_some() {
                effects.extend(press.drag(bindings, self.settings, self.modifiers, true));
            }
            effects.extend(press.release(bindings, self.modifiers));
        }
        effects
    }

    /// Turn the mouse wheel.
    ///
    /// Returns the effect of the [`MouseWheel`] event, given the effects of the
    /// pass that is currently shown.
    #[must_use]
    pub fn wheel<'a, E, B>(&self, delta: WheelDelta, bindings: &'a [B]) -> Option<E>
    where
        E: 'static,
        &'a MouseBinding<E>: TryFrom<&'a B>,
    {
        let position = self.position?;
        let mut hovered = self.hovered.iter();
        let handler: &Handler<MouseWheel, E> =
            hovered.find_map(|area| Handler::find(bindings, *area))?;
        Some(handler.call(&MouseWheel {
            position,
            delta,
            modifiers: self.modifiers,
        }))
    }

    /// Check if any button is held after being pressed in the window.
    pub(crate) const fn has_press(&self) -> bool {
        !self.presses.is_empty()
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
}

impl Press {
    /// Start or continue a drag, and end it if this is the `last` event.
    fn drag<'a, E, B>(
        &mut self,
        bindings: &'a [B],
        settings: MouseSettings,
        modifiers: Modifiers,
        last: bool,
    ) -> Option<E>
    where
        E: 'static,
        &'a MouseBinding<E>: TryFrom<&'a B>,
    {
        if self.ignored {
            return None;
        }
        let (start, position) = (self.start, self.position);
        let delta = position - self.last;
        let first = self.dragged.is_none();
        if delta == Vec2::ZERO && (first || !last) {
            return None;
        }
        let handler: &Handler<MouseDrag, E> = if let Some(area) = self.dragged {
            find_handler(bindings, area, self.button)?
        } else {
            let mut pressed = self.areas.iter();
            let handler = pressed.find_map(|area| find_handler(bindings, *area, self.button))?;
            let threshold = drag_threshold::<E, B>(bindings, handler.area());
            if start.distance(position) < threshold.unwrap_or(settings.drag_threshold) {
                return None;
            }
            handler
        };
        self.dragged = Some(handler.area());
        self.last = position;
        Some(handler.call(&MouseDrag {
            start,
            position,
            delta,
            first,
            last,
            modifiers,
        }))
    }

    /// Get the effect of a [`MouseRelease`].
    fn release<'a, E, B>(&self, bindings: &'a [B], modifiers: Modifiers) -> Option<E>
    where
        E: 'static,
        &'a MouseBinding<E>: TryFrom<&'a B>,
    {
        let mut pressed = self.areas.iter();
        let handler: &Handler<MouseRelease, E> =
            pressed.find_map(|area| find_handler(bindings, *area, self.button))?;
        Some(handler.call(&MouseRelease {
            position: self.position,
            modifiers,
        }))
    }
}

/// Get the drag threshold of an area, if it has its own.
///
/// The last one is used if it was set several times.
fn drag_threshold<'a, E, B>(bindings: &'a [B], area: StableId) -> Option<f64>
where
    E: 'static,
    &'a MouseBinding<E>: TryFrom<&'a B>,
{
    let mut bindings = bindings.iter().rev();
    bindings.find_map(|binding| {
        let binding: &MouseBinding<E> = binding.try_into().ok()?;
        match binding {
            MouseBinding::DragThreshold { area: id, distance } if *id == area => Some(*distance),
            _ => None,
        }
    })
}
