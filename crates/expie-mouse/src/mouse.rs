//! The mouse of a window.

use expie_elab::StableId;
use expie_input::{Areas, Modifiers, event::Handler};
use expie_paint::kurbo::{Point, Vec2};

use crate::{MouseBinding, MouseClick, MouseDrag};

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
    /// Position of the mouse, if it is inside of the window.
    position: Option<Point>,
    /// The area under the mouse, followed by all areas around it.
    hovered: Vec<StableId>,
    /// The current press of the main button, while it is held.
    press: Option<Press>,
}

/// Preferences of the user or the platform.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MouseSettings {
    /// Distance that the mouse has to move from where the main button was
    /// pressed for the press to become a [`MouseDrag`].
    ///
    /// Keeps a slightly unsteady press a [`MouseClick`]. Uses the same unit as
    /// positions of the mouse, so it should grow with the scale of the
    /// window if they do.
    pub drag_threshold: f64,
}

impl Default for MouseSettings {
    fn default() -> Self {
        Self { drag_threshold: 4. }
    }
}

/// Press of the main button.
#[derive(Debug, Clone)]
struct Press {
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
        if let (Some(press), Some(position)) = (&mut self.press, position) {
            press.position = position;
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

    /// Press the main button at the current position of the mouse.
    ///
    /// This changes the state of areas under the mouse, so a new pass is
    /// needed to show it.
    pub fn press(&mut self) {
        self.press = self.position.map(|start| Press {
            areas: self.hovered.clone(),
            start,
            last: start,
            position: start,
            dragged: None,
        });
    }

    /// Continue a drag, if the main button is held and the mouse has moved.
    ///
    /// Returns the effect of the [`MouseDrag`], given the effects of the pass
    /// that is currently shown. It includes all movement since the previous
    /// call, so calling this once per frame is enough.
    ///
    /// The drag is handled by the innermost of the pressed areas that has a
    /// handler for it. It starts once the mouse has moved by the
    /// [`MouseDragThreshold`] of that area, or
    /// [`MouseSettings::drag_threshold`].
    ///
    /// [`MouseDragThreshold`]: crate::MouseDragThreshold
    pub fn drag<'a, E, B>(&mut self, bindings: &'a [B]) -> Option<E>
    where
        E: 'static,
        &'a MouseBinding<E>: TryFrom<&'a B>,
    {
        self.send_drag(bindings, false)
    }

    /// Release the main button.
    ///
    /// Returns the effect of the [last](MouseDrag::last) event of a drag, or of
    /// a [`MouseClick`] if the press did not become a drag. Uses the areas and
    /// effects of the pass that is currently shown.
    ///
    /// This changes the state of pressed areas, so a new pass is needed to show
    /// it.
    pub fn release<'a, E, B>(&mut self, areas: &Areas, bindings: &'a [B]) -> Option<E>
    where
        E: 'static,
        &'a MouseBinding<E>: TryFrom<&'a B>,
    {
        let effect = self.send_drag(bindings, true);
        let press = self.press.take()?;
        if press.dragged.is_some() {
            return effect;
        }
        let position = self.position?;
        let mut hovered = self.hovered.iter();
        let area = hovered.find(|area| press.areas.contains(area))?;
        areas.send(
            bindings,
            *area,
            &MouseClick {
                position,
                modifiers: self.modifiers,
            },
        )
    }

    /// End the current press without a [`MouseClick`].
    ///
    /// Used when the system takes the mouse away, so the release of the button
    /// will never be known. Returns the effect of the [last](MouseDrag::last)
    /// event if the press has become a drag.
    ///
    /// This changes the state of pressed areas, so a new pass is needed to show
    /// it.
    pub fn cancel<'a, E, B>(&mut self, bindings: &'a [B]) -> Option<E>
    where
        E: 'static,
        &'a MouseBinding<E>: TryFrom<&'a B>,
    {
        let dragged = self.press.as_ref()?.dragged.is_some();
        let effect = dragged.then(|| self.send_drag(bindings, true));
        self.press = None;
        effect.flatten()
    }

    /// Start or continue a drag, and end it if this is the `last` event.
    fn send_drag<'a, E, B>(&mut self, bindings: &'a [B], last: bool) -> Option<E>
    where
        E: 'static,
        &'a MouseBinding<E>: TryFrom<&'a B>,
    {
        let press = self.press.as_mut()?;
        let (start, position) = (press.start, press.position);
        let delta = position - press.last;
        let first = press.dragged.is_none();
        if delta == Vec2::ZERO && (first || !last) {
            return None;
        }
        let handler: &Handler<MouseDrag, E> = if let Some(area) = press.dragged {
            Handler::find(bindings, area)?
        } else {
            let mut pressed = press.areas.iter();
            let handler = pressed.find_map(|area| Handler::find(bindings, *area))?;
            let threshold = drag_threshold::<E, B>(bindings, handler.area());
            if start.distance(position) < threshold.unwrap_or(self.settings.drag_threshold) {
                return None;
            }
            handler
        };
        press.dragged = Some(handler.area());
        press.last = position;
        Some(handler.call(&MouseDrag {
            start,
            position,
            delta,
            first,
            last,
            modifiers: self.modifiers,
        }))
    }

    /// Check if the main button is held after being pressed in the window.
    pub(crate) const fn has_press(&self) -> bool {
        self.press.is_some()
    }

    /// Check if the main button was pressed on an area, or on another area
    /// inside of it, and is still held.
    #[must_use = "getter"]
    pub fn is_pressed(&self, area: StableId) -> bool {
        let press = self.press.as_ref();
        press.is_some_and(|press| press.areas.contains(&area))
    }

    /// Check if an area is handling a drag.
    #[must_use = "getter"]
    pub fn is_dragged(&self, area: StableId) -> bool {
        let press = self.press.as_ref();
        press.is_some_and(|press| press.dragged == Some(area))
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
