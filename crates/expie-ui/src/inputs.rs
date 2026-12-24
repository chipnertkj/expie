//! Kit with all input devices.

use expie_input::{InputResponse, InputStore};
use expie_layout::LayoutStore;
use expie_mouse::{Mouse, MouseBinding, MouseSettings, input::MouseInput};
use expie_paint::PaintStore;
use expie_text::TextStore;

use crate::{Kit, UiFrame, UiStore};

/// [`Kit`] with every input device supported by `expie`.
///
/// This is currently the mouse.
#[derive(Debug, Clone)]
pub struct AllInputs {
    /// The mouse of the window.
    pub mouse: Mouse,
}

/// Uses the settings of the system.
impl Default for AllInputs {
    fn default() -> Self {
        Self {
            mouse: Mouse::new(MouseSettings::from_system()),
        }
    }
}

impl Kit for AllInputs {
    type Store<'id> = AllInputsStore<'id>;
    type Binding<E> = MouseBinding<E>;
    type Input = MouseInput;

    fn store<'id>(&self, ui: UiStore<'id>) -> Self::Store<'id> {
        let mouse = self.mouse.clone();
        AllInputsStore { ui, mouse }
    }

    fn map_effect<Old, New, F>(binding: Self::Binding<Old>, map: F) -> Self::Binding<New>
    where
        Old: 'static,
        New: 'static,
        F: Clone + Fn(Old) -> New + 'static,
    {
        binding.map(map)
    }

    fn handle_input<E: 'static>(
        &mut self,
        input: Self::Input,
        shown: &UiFrame<Self::Binding<E>>,
    ) -> InputResponse<E> {
        self.mouse.handle(input, &shown.areas, &shown.bindings)
    }

    fn continue_input<E: 'static>(&mut self, shown: &UiFrame<Self::Binding<E>>) -> Vec<E> {
        let effect = self.mouse.drag(&shown.areas, &shown.bindings);
        effect.into_iter().collect()
    }

    fn replace_frame<E: 'static>(
        &mut self,
        shown: Option<&UiFrame<Self::Binding<E>>>,
        next: &UiFrame<Self::Binding<E>>,
    ) -> InputResponse<E> {
        let effects = shown.map_or_else(Vec::new, |shown| {
            let mouse = &mut self.mouse;
            mouse.release_missing(&shown.areas, &shown.bindings, &next.areas)
        });
        let redraw = self.mouse.update(&next.areas) || !effects.is_empty();
        InputResponse { effects, redraw }
    }
}

/// Store of the [`AllInputs`] kit.
#[derive(Debug)]
pub struct AllInputsStore<'id> {
    /// Parts that do not depend on input devices.
    ui: UiStore<'id>,
    /// Mouse part of the store.
    mouse: Mouse,
}

impl<'id> From<AllInputsStore<'id>> for UiStore<'id> {
    fn from(AllInputsStore { ui, mouse: _ }: AllInputsStore<'id>) -> Self {
        ui
    }
}

impl AsRef<Mouse> for AllInputsStore<'_> {
    fn as_ref(&self) -> &Mouse {
        &self.mouse
    }
}

/// Implement access to a part of the [`UiStore`].
macro_rules! impl_part {
    (AsRef<$part:ty>) => {
        impl<'id> AsRef<$part> for AllInputsStore<'id> {
            fn as_ref(&self) -> &$part {
                self.ui.as_ref()
            }
        }
    };
    (AsMut<$part:ty>) => {
        impl<'id> AsMut<$part> for AllInputsStore<'id> {
            fn as_mut(&mut self) -> &mut $part {
                self.ui.as_mut()
            }
        }
    };
}

impl_part!(AsRef<LayoutStore<'id>>);
impl_part!(AsMut<LayoutStore<'id>>);
impl_part!(AsRef<PaintStore<'id>>);
impl_part!(AsMut<PaintStore<'id>>);
impl_part!(AsRef<TextStore>);
impl_part!(AsRef<InputStore>);
impl_part!(AsMut<InputStore>);
