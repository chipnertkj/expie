//! Host used by paint tests, holding both layout and paint.

use expie_elab::{EffectDialect, Effects, Hierarchy, Host};
use expie_layout::LayoutStore;
use expie_paint::{PaintStore, Scene, error::PaintError};
use expie_solver::Tolerance;

/// A host that solves layout, then draws paints using the result.
pub struct TestHost;

/// Store of the [`TestHost`].
#[derive(Default)]
pub struct TestStore<'id> {
    /// Layout part of the store.
    layout: LayoutStore<'id>,
    /// Paint part of the store.
    paint: PaintStore<'id>,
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

impl Host for TestHost {
    type Store<'id> = TestStore<'id>;
    type Output<'id, D: EffectDialect + 'id, E: 'id> = Result<Scene, PaintError>;

    fn new_store<'id>(&self) -> Self::Store<'id> {
        TestStore::default()
    }

    fn finalize_pass<'id, D: EffectDialect + 'id, E: 'id>(
        &self,
        hierarchy: Hierarchy<'id>,
        store: Self::Store<'id>,
        _effects: Effects<'id, D, E>,
    ) -> Self::Output<'id, D, E> {
        let TestStore { layout, paint } = store;
        let layout = layout
            .solve(&hierarchy, Tolerance::default())
            .expect("layout");
        paint.render(&hierarchy, &layout)
    }
}

/// Lower a tree and draw its paints.
macro_rules! render {
    ($term:expr) => {
        $crate::common::TestHost.scope(|mut pass, mut effects: ::expie_elab::NoEffects| {
            pass.cx(&mut effects, |mut cx| $term.lower(&mut cx));
            pass.finalize(effects)
        })
    };
}

pub(crate) use render;

/// Assert that a scene has the same contents as one drawn by hand.
#[track_caller]
pub fn assert_scene_eq(scene: &Scene, draw: impl FnOnce(&mut Scene)) {
    let mut expected = Scene::new();
    draw(&mut expected);
    let [scene, expected] = [scene, &expected].map(Scene::encoding);
    assert_eq!(scene.path_data, expected.path_data);
    let [tags, expected_tags] =
        [scene, expected].map(|scene| scene.draw_tags.iter().map(|tag| tag.0).collect::<Vec<_>>());
    assert_eq!(tags, expected_tags);
    assert_eq!(scene.draw_data, expected.draw_data);
    assert_eq!(scene.transforms, expected.transforms);
    assert_eq!(scene.styles, expected.styles);
}
