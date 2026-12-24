//! Host of a user interface.

use std::marker::PhantomData;

use expie_elab::{EffectDialect, Effects, Hierarchy, Host};
use expie_input::{Areas, InputStore};
use expie_layout::{LayoutStore, primitive::unit::SceneMetrics};
use expie_paint::{PaintStore, Scene};
use expie_solver::Tolerance;
use expie_text::{TextEngine, TextStore};

use crate::{AllInputs, Kit, UiStore, error::BuildError};

/// [`Host`] that turns a [`View`] into a [`UiFrame`].
///
/// [`View`]: crate::View
#[derive(Debug, Default)]
pub struct UiHost<K = AllInputs> {
    /// Provides the store, and handles input.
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

/// Everything needed to show a [`View`] and to handle input while it is shown.
///
/// [`View`]: crate::View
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

/// [`EffectDialect`] that encodes effects using [`Kit::Binding`].
#[derive(Debug, Clone, Copy)]
pub struct UiDialect<K = AllInputs>(/** The kit in use. */ PhantomData<K>);

impl<K: Kit> EffectDialect for UiDialect<K> {
    type Binding<E> = K::Binding<E>;

    fn map_effect<Old, New, F>(binding: Self::Binding<Old>, map: F) -> Self::Binding<New>
    where
        Old: 'static,
        New: 'static,
        F: Clone + Fn(Old) -> New + 'static,
    {
        K::map_effect(binding, map)
    }
}
