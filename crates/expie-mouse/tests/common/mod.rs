//! Host used by mouse tests, holding layout, paint, input and the mouse.

use expie_elab::{EffectDialect, Effects, Hierarchy, Host};
use expie_input::{Areas, InputStore};
use expie_layout::{LayoutStore, primitive::unit::SceneMetrics};
use expie_mouse::Mouse;
use expie_paint::PaintStore;
use expie_solver::Tolerance;

/// Host that outputs the areas and effects of a pass.
#[derive(Default)]
pub struct TestHost {
    /// The mouse read by areas.
    pub mouse: Mouse,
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
            layout: LayoutStore::new(SceneMetrics::default()),
            paint: PaintStore::default(),
            input: InputStore::default(),
            mouse: self.mouse.clone(),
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
        let regions = paint.regions(&hierarchy, &layout, SceneMetrics::default());
        (input.finish(regions.expect("regions")), effects)
    }
}
