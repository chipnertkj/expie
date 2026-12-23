//! Handlers of mouse events.

use expie_elab::{EffectDialect, StableId};
use expie_input::event::{Event, Handler};

use crate::event::{
    MouseButton, MouseClick, MouseDoubleClick, MouseDrag, MousePress, MouseRelease, MouseWheel,
};

/// Handler of a mouse event, or a setting used while handling it.
///
/// Apps that also use events from other crates should make this a variant of
/// their own [`EffectDialect::Binding`].
#[derive(Debug)]
pub struct MouseBinding<E> {
    /// What the binding does.
    pub(crate) kind: BindingKind<E>,
}

impl<E: 'static> MouseBinding<E> {
    /// Change the type of effect using `map`.
    ///
    /// Used to implement [`EffectDialect::map_effect`].
    #[must_use = "conversion"]
    pub fn map<New: 'static>(self, map: impl Fn(E) -> New + 'static) -> MouseBinding<New> {
        self.kind.map(map).into()
    }
}

impl<E> From<BindingKind<E>> for MouseBinding<E> {
    fn from(kind: BindingKind<E>) -> Self {
        Self { kind }
    }
}

/// Kinds of [`MouseBinding`].
#[derive(Debug)]
pub(crate) enum BindingKind<E> {
    /// Handler of [`MousePress`].
    Press {
        /// The button that has to be pressed.
        button: MouseButton,
        /// The function to call.
        handler: Handler<MousePress, E>,
    },
    /// Handler of [`MouseRelease`].
    Release {
        /// The button that has to be released.
        button: MouseButton,
        /// The function to call.
        handler: Handler<MouseRelease, E>,
    },
    /// Handler of [`MouseClick`].
    Click {
        /// The button that has to be clicked.
        button: MouseButton,
        /// The function to call.
        handler: Handler<MouseClick, E>,
    },
    /// Handler of [`MouseDoubleClick`].
    DoubleClick {
        /// The button that has to be clicked.
        button: MouseButton,
        /// The function to call.
        handler: Handler<MouseDoubleClick, E>,
    },
    /// Handler of [`MouseDrag`].
    Drag {
        /// The button that has to be held.
        button: MouseButton,
        /// The function to call.
        handler: Handler<MouseDrag, E>,
    },
    /// Handler of [`MouseWheel`].
    Wheel(Handler<MouseWheel, E>),
    /// Drag threshold of a single area, set by [`MouseDragThreshold`].
    ///
    /// [`MouseDragThreshold`]: crate::area::MouseDragThreshold
    DragThreshold {
        /// The area that handles the drag.
        area: StableId,
        /// Replaces [`MouseSettings::drag_threshold`].
        ///
        /// [`MouseSettings::drag_threshold`]: crate::MouseSettings::drag_threshold
        distance: f64,
    },
}

impl<E: 'static> BindingKind<E> {
    /// Change the type of effect using `map`.
    fn map<New: 'static>(self, map: impl Fn(E) -> New + 'static) -> BindingKind<New> {
        match self {
            Self::Press { button, handler } => BindingKind::Press {
                button,
                handler: handler.map(map),
            },
            Self::Release { button, handler } => BindingKind::Release {
                button,
                handler: handler.map(map),
            },
            Self::Click { button, handler } => BindingKind::Click {
                button,
                handler: handler.map(map),
            },
            Self::DoubleClick { button, handler } => BindingKind::DoubleClick {
                button,
                handler: handler.map(map),
            },
            Self::Drag { button, handler } => BindingKind::Drag {
                button,
                handler: handler.map(map),
            },
            Self::Wheel(handler) => BindingKind::Wheel(handler.map(map)),
            Self::DragThreshold { area, distance } => BindingKind::DragThreshold { area, distance },
        }
    }
}

/// [`EffectDialect`] for apps that only use events from this crate.
#[derive(Debug, Clone, Copy)]
pub struct MouseDialect;

impl EffectDialect for MouseDialect {
    type Binding<E> = MouseBinding<E>;

    fn map_effect<Old, New, F>(binding: Self::Binding<Old>, map: F) -> Self::Binding<New>
    where
        Old: 'static,
        New: 'static,
        F: Clone + Fn(Old) -> New + 'static,
    {
        binding.map(map)
    }
}

/// Event that is caused by one of the buttons.
pub(crate) trait ButtonEvent: Sized {
    /// Get the handler of this event, and its button.
    fn button_handler<E>(binding: &MouseBinding<E>) -> Option<(MouseButton, &Handler<Self, E>)>;
}

/// Implement events that are caused by one of the buttons.
macro_rules! impl_button_event {
    ($event:ty, $binding:ident) => {
        impl ButtonEvent for $event {
            fn button_handler<E>(
                binding: &MouseBinding<E>,
            ) -> Option<(MouseButton, &Handler<Self, E>)> {
                match &binding.kind {
                    BindingKind::$binding { button, handler } => Some((*button, handler)),
                    _ => None,
                }
            }
        }

        impl Event for $event {
            type Binding<E: 'static> = MouseBinding<E>;

            fn bind<E: 'static>(handler: Handler<Self, E>) -> Self::Binding<E> {
                let button = MouseButton::Main;
                BindingKind::$binding { button, handler }.into()
            }

            fn handler<E: 'static>(binding: &Self::Binding<E>) -> Option<&Handler<Self, E>> {
                let (button, handler) = Self::button_handler(binding)?;
                (button == MouseButton::Main).then_some(handler)
            }
        }
    };
}

impl_button_event!(MousePress, Press);
impl_button_event!(MouseRelease, Release);
impl_button_event!(MouseClick, Click);
impl_button_event!(MouseDoubleClick, DoubleClick);
impl_button_event!(MouseDrag, Drag);

impl Event for MouseWheel {
    type Binding<E: 'static> = MouseBinding<E>;

    fn bind<E: 'static>(handler: Handler<Self, E>) -> Self::Binding<E> {
        BindingKind::Wheel(handler).into()
    }

    fn handler<E: 'static>(binding: &Self::Binding<E>) -> Option<&Handler<Self, E>> {
        match &binding.kind {
            BindingKind::Wheel(handler) => Some(handler),
            _ => None,
        }
    }
}
