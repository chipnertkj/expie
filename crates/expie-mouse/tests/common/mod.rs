//! Host used by mouse tests, holding layout, paint, input and the mouse.

use std::{
    ops::{Deref, DerefMut},
    time::Duration,
};

use expie_elab::{EffectDialect, Effects, Hierarchy, Host};
use expie_input::{Areas, InputStore, Modifiers};
use expie_layout::{LayoutStore, primitive::unit::SceneMetrics};
use expie_mouse::{
    Mouse, MouseBinding, MouseResponse, MouseSettings,
    event::MouseButton,
    input::{MouseInput, MouseInputKind},
};
use expie_paint::{PaintStore, kurbo::Point};
use expie_solver::Tolerance;

/// Host that outputs the areas and effects of a pass.
#[derive(Default)]
pub struct TestHost {
    /// The mouse read by areas.
    pub mouse: TestMouse,
    /// Metrics used for layout and paint.
    pub scene_metrics: SceneMetrics,
}

/// Store of the [`TestHost`].
pub struct TestStore<'id> {
    /// Layout part of the store.
    layout: LayoutStore<'id>,
    /// Paint part of the store.
    paint: PaintStore<'id>,
    /// Input part of the store.
    input: InputStore,
    /// Mouse part of the store.
    mouse: Mouse,
}

/// Implement access to a part of the [`TestStore`].
macro_rules! impl_store {
    ($field:ident: $part:ty) => {
        impl<'id> AsRef<$part> for TestStore<'id> {
            fn as_ref(&self) -> &$part {
                &self.$field
            }
        }

        impl<'id> AsMut<$part> for TestStore<'id> {
            fn as_mut(&mut self) -> &mut $part {
                &mut self.$field
            }
        }
    };
}

impl_store!(layout: LayoutStore<'id>);
impl_store!(paint: PaintStore<'id>);
impl_store!(input: InputStore);
impl_store!(mouse: Mouse);

impl Host for TestHost {
    type Store<'id> = TestStore<'id>;
    type Output<'id, D: EffectDialect + 'id, E: 'id> = (Areas, Effects<D, E>);

    fn new_store<'id>(&self) -> Self::Store<'id> {
        TestStore {
            layout: LayoutStore::new(self.scene_metrics),
            paint: PaintStore::default(),
            input: InputStore::default(),
            mouse: Mouse::clone(&self.mouse),
        }
    }

    fn finalize_pass<'id, D: EffectDialect + 'id, E: 'id>(
        &self,
        hierarchy: Hierarchy<'id>,
        store: Self::Store<'id>,
        effects: Effects<D, E>,
    ) -> Self::Output<'id, D, E> {
        let TestStore {
            layout,
            paint,
            input,
            mouse: _,
        } = store;
        let layout = layout.solve(&hierarchy, Tolerance::default());
        let layout = layout.expect("layout");
        let regions = paint.regions(&hierarchy, &layout, self.scene_metrics);
        (input.finish(regions.expect("regions")), effects)
    }
}

/// Mouse that is moved by a test.
#[derive(Default)]
pub struct TestMouse {
    /// The mouse that receives input.
    mouse: Mouse,
    /// Position of the last input.
    position: Point,
    /// Modifier keys to include in input.
    pub modifiers: Modifiers,
    /// Time to include in input.
    pub time: Duration,
}

impl Deref for TestMouse {
    type Target = Mouse;

    fn deref(&self) -> &Mouse {
        &self.mouse
    }
}

impl DerefMut for TestMouse {
    fn deref_mut(&mut self) -> &mut Mouse {
        &mut self.mouse
    }
}

#[allow(dead_code, reason = "each test uses only some of these")]
impl TestMouse {
    /// Create a mouse that is outside of the window.
    pub fn new(settings: MouseSettings) -> Self {
        Self {
            mouse: Mouse::new(settings),
            ..Self::default()
        }
    }

    /// Handle input with the current modifier keys and time.
    pub fn input<E: 'static>(
        &mut self,
        kind: MouseInputKind,
        areas: &Areas,
        bindings: &[MouseBinding<E>],
    ) -> MouseResponse<E> {
        let input = MouseInput {
            kind,
            modifiers: self.modifiers,
            time: self.time,
        };
        self.mouse.handle(input, areas, bindings)
    }

    /// Move to a position, or outside of the window.
    ///
    /// Returns `true` if this needs a redraw.
    pub fn move_to(&mut self, areas: &Areas, position: Option<Point>) -> bool {
        self.position = position.unwrap_or(self.position);
        let kind = position.map_or(MouseInputKind::Leave, MouseInputKind::Move);
        self.input::<()>(kind, areas, &[]).redraw
    }

    /// Press a button, and return the only effect.
    pub fn press<E: 'static>(
        &mut self,
        button: MouseButton,
        areas: &Areas,
        bindings: &[MouseBinding<E>],
    ) -> Option<E> {
        let kind = MouseInputKind::Press(button, self.position);
        let mut effects = self.input(kind, areas, bindings).effects;
        assert!(effects.len() <= 1);
        effects.pop()
    }

    /// Release a button.
    pub fn release<E: 'static>(
        &mut self,
        button: MouseButton,
        areas: &Areas,
        bindings: &[MouseBinding<E>],
    ) -> Vec<E> {
        let kind = MouseInputKind::Release(button, self.position);
        self.input(kind, areas, bindings).effects
    }

    /// Take the mouse away.
    pub fn cancel<E: 'static>(&mut self, areas: &Areas, bindings: &[MouseBinding<E>]) -> Vec<E> {
        self.input(MouseInputKind::Cancel, areas, bindings).effects
    }
}
