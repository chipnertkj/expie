//! Host used by text tests, holding layout, paint and text.

use expie_elab::{EffectDialect, Effects, Hierarchy, Host};
use expie_layout::{
    LayoutStore,
    error::LayoutError,
    primitive::{Aabb, unit::SceneMetrics},
};
use expie_paint::{PaintStore, Scene, kurbo::Rect};
use expie_solver::Tolerance;
use expie_text::{TextEngine, TextStore};

/// A host that solves layout, then draws paints using the result.
#[derive(Default)]
pub struct TestHost {
    /// Metrics used for layout, paint and text.
    pub scene_metrics: SceneMetrics,
    /// Fonts and cached text.
    pub text: TextEngine,
}

/// Store of the [`TestHost`].
pub struct TestStore<'id> {
    /// Layout part of the store.
    layout: LayoutStore<'id>,
    /// Paint part of the store.
    paint: PaintStore<'id>,
    /// Text part of the store.
    text: TextStore,
}

/// Output of the [`TestHost`].
pub struct TestOutput {
    /// Areas of the layout nodes, in the order they were lowered.
    pub areas: Vec<Rect>,
    /// The painted scene.
    pub scene: Scene,
}

impl<'id> AsRef<LayoutStore<'id>> for TestStore<'id> {
    fn as_ref(&self) -> &LayoutStore<'id> {
        &self.layout
    }
}

impl<'id> AsMut<LayoutStore<'id>> for TestStore<'id> {
    fn as_mut(&mut self) -> &mut LayoutStore<'id> {
        &mut self.layout
    }
}

impl<'id> AsMut<PaintStore<'id>> for TestStore<'id> {
    fn as_mut(&mut self) -> &mut PaintStore<'id> {
        &mut self.paint
    }
}

impl AsRef<TextStore> for TestStore<'_> {
    fn as_ref(&self) -> &TextStore {
        &self.text
    }
}

impl Host for TestHost {
    type Store<'id> = TestStore<'id>;
    type Output<'id, D: EffectDialect + 'id, E: 'id> = Result<TestOutput, LayoutError>;

    fn new_store<'id>(&self) -> Self::Store<'id> {
        TestStore {
            layout: LayoutStore::new(self.scene_metrics),
            paint: PaintStore::default(),
            text: TextStore::new(&self.text),
        }
    }

    fn finalize_pass<'id, D: EffectDialect + 'id, E: 'id>(
        &self,
        hierarchy: Hierarchy<'id>,
        store: Self::Store<'id>,
        _effects: Effects<'id, D, E>,
    ) -> Self::Output<'id, D, E> {
        let TestStore { layout, paint, .. } = store;
        let layout = layout.solve(&hierarchy, Tolerance::default())?;
        let areas = layout.iter().map(|(_, take)| to_rect(take)).collect();
        let scene = paint
            .render(&hierarchy, &layout, self.scene_metrics)
            .expect("paint");
        Ok(TestOutput { areas, scene })
    }
}

/// Convert the area of a node.
fn to_rect(aabb: &Aabb<f32>) -> Rect {
    let Aabb { origin, size } = aabb.map(f64::from);
    Rect::from_origin_size((origin.x, origin.y), (size.width, size.height))
}

/// Lower a tree and draw its paints, with a name for the pass.
macro_rules! render {
    ($host:expr, |$pass:ident| $term:expr) => {
        $host.scope(|mut $pass, mut effects: ::expie_elab::NoEffects| {
            let term = $term;
            $pass.cx(&mut effects, |mut cx| term.lower(&mut cx));
            $pass.finalize(effects)
        })
    };
}

pub(crate) use render;
