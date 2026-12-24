//! Host of a user interface.

use expie_elab::{EffectDialect, Effects, Hierarchy, Host};
use expie_input::{Areas, InputStore};
use expie_layout::{LayoutStore, primitive::unit::SceneMetrics};
use expie_paint::{PaintStore, Scene};
use expie_solver::Tolerance;
use expie_text::{TextEngine, TextStore};

use crate::{AllInputs, Kit, UiStore, error::BuildError};

/// [`Host`] that turns a term into a [`UiFrame`].
#[derive(Debug, Default)]
pub struct UiHost<K = AllInputs> {
    /// Provides the store.
    pub kit: K,
    /// Fonts and cached text.
    pub text: TextEngine,
    /// Metrics used for layout, paint and text.
    pub scene_metrics: SceneMetrics,
}

impl<K: Kit> Host for UiHost<K> {
    type Store<'id> = K::Store<'id>;
    type Output<'id, D: EffectDialect + 'id, E: 'id> = Result<UiFrame<D::Binding<E>>, BuildError>;

    fn new_store<'id>(&self) -> Self::Store<'id> {
        self.kit.store(UiStore {
            layout: LayoutStore::new(self.scene_metrics),
            paint: PaintStore::default(),
            text: TextStore::new(&self.text),
            input: InputStore::default(),
        })
    }

    fn finalize_pass<'id, D: EffectDialect + 'id, E: 'id>(
        &self,
        hierarchy: Hierarchy<'id>,
        store: Self::Store<'id>,
        effects: Effects<D, E>,
    ) -> Self::Output<'id, D, E> {
        let UiStore {
            layout,
            paint,
            input,
            ..
        } = store.into();
        let layout = layout.solve(&hierarchy, Tolerance::default())?;
        let regions = paint.regions(&hierarchy, &layout, self.scene_metrics)?;
        let scene = paint.render(&hierarchy, &layout, self.scene_metrics)?;
        Ok(UiFrame {
            scene,
            areas: input.finish(regions),
            bindings: effects.into_vec(),
        })
    }
}

/// Everything needed to show a term and to handle input while it is shown.
#[derive(derive_more::Debug)]
pub struct UiFrame<B> {
    /// Scene to draw in the window.
    #[debug(skip)]
    pub scene: Scene,
    /// Areas that receive input.
    pub areas: Areas,
    /// Handlers of the areas.
    #[debug(skip)]
    pub bindings: Vec<B>,
}
