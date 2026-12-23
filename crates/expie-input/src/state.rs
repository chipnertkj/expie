//! State that the contents of an area can depend on.

use expie_elab::{StableId, for_each_tuple_12};
use expie_paint::kurbo::{Point, Vec2};

use crate::{Areas, Click, Drag, InputBinding, InputStore, Modifiers, event::Handler};

/// State of the pointer, kept by an app between passes.
///
/// A new pass reads it through an [`InputStore`]. An app updates it whenever
/// the pointer moves, using the [`Areas`] that are currently shown.
///
/// The layout of a new pass may place a different area under the pointer. Call
/// [`Self::update`] before showing the pass, and repeat the pass once if the
/// state has changed.
#[derive(Debug, Clone, Default)]
pub struct InputState {
    /// Can be changed at any time, for example when the window moves to a
    /// monitor with a different scale.
    pub settings: InputSettings,
    /// Modifier keys to include in events.
    ///
    /// Should be changed whenever the window reports a different set of keys.
    pub modifiers: Modifiers,
    /// Position of the pointer, if it is inside of the window.
    pointer: Option<Point>,
    /// The area under the pointer, followed by all areas around it.
    hovered: Vec<StableId>,
    /// The current press of the main button, while it is held.
    press: Option<Press>,
}

/// Preferences of the user or the platform.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InputSettings {
    /// Distance that the pointer has to move from where the main button was
    /// pressed for the press to become a [`Drag`].
    ///
    /// Keeps a slightly unsteady press a [`Click`]. Uses the same unit as
    /// positions of the pointer, so it should grow with the scale of the
    /// window if they do.
    pub drag_threshold: f64,
}

impl Default for InputSettings {
    fn default() -> Self {
        Self { drag_threshold: 4. }
    }
}

/// Press of the main button.
#[derive(Debug, Clone)]
struct Press {
    /// The area that was pressed, followed by all areas around it.
    areas: Vec<StableId>,
    /// Position of the pointer when the button was pressed.
    start: Point,
    /// Position of the pointer in the last [`Drag`], or [`Self::start`].
    last: Point,
    /// The area that handles the drag, once the press has become one.
    dragged: Option<StableId>,
}

impl InputState {
    /// Create the state of a pointer that is outside of the window.
    #[must_use = "constructor"]
    pub fn new(settings: InputSettings) -> Self {
        Self {
            settings,
            ..Self::default()
        }
    }

    /// Move the pointer to `position`, or outside of the window if it is
    /// [`None`].
    ///
    /// Returns `true` if this changes the state of any area.
    pub fn move_pointer(&mut self, areas: &Areas, position: Option<Point>) -> bool {
        self.pointer = position;
        self.update(areas)
    }

    /// Update the state to match a different set of `areas`.
    ///
    /// Returns `true` if this changes the state of any area.
    pub fn update(&mut self, areas: &Areas) -> bool {
        let top = self.pointer.and_then(|position| areas.at(position));
        let hovered = top.map(|area| areas.outwards(area).collect());
        let previous = std::mem::replace(&mut self.hovered, hovered.unwrap_or_default());
        previous != self.hovered
    }

    /// Check if the pointer is over an area, or over another area inside of it.
    #[must_use = "getter"]
    pub fn is_hovered(&self, area: StableId) -> bool {
        self.hovered.contains(&area)
    }

    /// Press the main button at the current position of the pointer.
    ///
    /// This changes the state of areas under the pointer, so a new pass is
    /// needed to show it.
    pub fn press_pointer(&mut self) {
        self.press = self.pointer.map(|start| Press {
            areas: self.hovered.clone(),
            start,
            last: start,
            dragged: None,
        });
    }

    /// Continue a drag, if the main button is held and the pointer has moved.
    ///
    /// Returns the effect of the [`Drag`], given the areas and effects of the
    /// pass that is currently shown. It includes all movement since the
    /// previous call, so calling this once per frame is enough.
    ///
    /// The drag is handled by the innermost of the pressed areas that has a
    /// handler for it. It starts once the pointer has moved by the
    /// [`DragThreshold`] of that area, or [`InputSettings::drag_threshold`].
    ///
    /// [`DragThreshold`]: crate::DragThreshold
    pub fn drag_pointer<'a, E, B>(&mut self, areas: &Areas, bindings: &'a [B]) -> Option<E>
    where
        E: 'static,
        &'a InputBinding<E>: TryFrom<&'a B>,
    {
        self.send_drag(areas, bindings, false)
    }

    /// Release the main button.
    ///
    /// Returns the effect of the [last](Drag::last) event of a drag, or of a
    /// [`Click`] if the press did not become a drag. Uses the areas and effects
    /// of the pass that is currently shown.
    ///
    /// This changes the state of pressed areas, so a new pass is needed to show
    /// it.
    pub fn release_pointer<'a, E, B>(&mut self, areas: &Areas, bindings: &'a [B]) -> Option<E>
    where
        E: 'static,
        &'a InputBinding<E>: TryFrom<&'a B>,
    {
        let effect = self.send_drag(areas, bindings, true);
        let press = self.press.take()?;
        if press.dragged.is_some() {
            return effect;
        }
        let position = self.pointer?;
        let mut hovered = self.hovered.iter();
        let area = hovered.find(|area| press.areas.contains(area))?;
        areas.send(
            bindings,
            *area,
            &Click {
                position,
                modifiers: self.modifiers,
            },
        )
    }

    /// Start or continue a drag, and end it if this is the `last` event.
    fn send_drag<'a, E, B>(&mut self, areas: &Areas, bindings: &'a [B], last: bool) -> Option<E>
    where
        E: 'static,
        &'a InputBinding<E>: TryFrom<&'a B>,
    {
        let press = self.press.as_mut()?;
        // A drag has to end even if the pointer is outside of the window.
        let position = self.pointer.unwrap_or(press.last);
        let (start, delta) = (press.start, position - press.last);
        let first = press.dragged.is_none();
        if delta == Vec2::ZERO && (first || !last) {
            return None;
        }
        let handler: &Handler<Drag, E> = if let Some(area) = press.dragged {
            Handler::find(bindings, area)?
        } else {
            let mut pressed = press.areas.iter();
            let handler = pressed.find_map(|area| Handler::find(bindings, *area))?;
            let threshold = areas.drag_threshold(handler.area());
            if start.distance(position) < threshold.unwrap_or(self.settings.drag_threshold) {
                return None;
            }
            handler
        };
        press.dragged = Some(handler.area());
        press.last = position;
        Some(handler.call(&Drag {
            start,
            position,
            delta,
            first,
            last,
            modifiers: self.modifiers,
        }))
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

/// State that can be passed to the contents of an area using [`area_with`].
///
/// Implemented for each kind of state, using the part of the store `S` that it
/// comes from. Tuples read several kinds of state, in any order.
///
/// [`area_with`]: crate::term::area_with
pub trait ReadState<S> {
    /// Get the state of an area.
    fn read(store: &S, area: StableId) -> Self;
}

/// What the pointer is doing with an area, for example to highlight a button
/// under it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AreaState {
    /// Whether the pointer is over the area, or over another area inside of it.
    pub hovered: bool,
    /// Whether the main button was pressed on the area, or on another area
    /// inside of it, and is still held.
    ///
    /// Stays `true` when the pointer leaves the area. Releasing the button
    /// there is not a click, so a button should look pressed only if
    /// [`Self::hovered`] is also `true`.
    pub pressed: bool,
    /// Whether the area is handling a [`Drag`] that has not ended yet.
    pub dragged: bool,
}

impl<S: AsRef<InputStore>> ReadState<S> for AreaState {
    fn read(store: &S, area: StableId) -> Self {
        let state = store.as_ref().state();
        Self {
            hovered: state.is_hovered(area),
            pressed: state.is_pressed(area),
            dragged: state.is_dragged(area),
        }
    }
}

/// Used by areas with contents that do not depend on any state.
impl<S> ReadState<S> for () {
    fn read(_store: &S, _area: StableId) -> Self {}
}

/// Implement [`ReadState`] for a tuple of states.
macro_rules! impl_tuple_state {
    ($($name:ident),* $(,)?) => {
        impl<STORE, $($name: ReadState<STORE>),*> ReadState<STORE> for ($($name),*,) {
            fn read(store: &STORE, area: StableId) -> Self {
                ($($name::read(store, area)),*,)
            }
        }
    };
}

for_each_tuple_12!(impl_tuple_state);
