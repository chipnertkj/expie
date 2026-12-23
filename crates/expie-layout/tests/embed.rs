//! Verify that a [`LayoutStore`] can be used as a part of another host's store.

use expie_elab::{EffectDialect, Effects, Hierarchy, Host, NoEffects, markers, trait_prelude::*};
use expie_layout::{LayoutStore, assert_matches_aabb, error::LayoutError, term_prelude::*};
use expie_solver::Tolerance;

/// A host that needs layout, but also collects data of its own.
struct EmbeddingHost;

/// Store of the [`EmbeddingHost`].
#[derive(Default)]
struct EmbeddingStore<'id> {
    /// Layout part of the store.
    layout: LayoutStore<'id>,
    /// Other data collected during lowering.
    names: Vec<&'static str>,
}

impl<'id> AsRef<LayoutStore<'id>> for EmbeddingStore<'id> {
    fn as_ref(&self) -> &LayoutStore<'id> {
        &self.layout
    }
}

impl<'id> AsMut<LayoutStore<'id>> for EmbeddingStore<'id> {
    fn as_mut(&mut self) -> &mut LayoutStore<'id> {
        &mut self.layout
    }
}

impl Host for EmbeddingHost {
    type Store<'id> = EmbeddingStore<'id>;
    type Output<'id, D: EffectDialect + 'id, E: 'id> =
        Result<(Layout<'id, Float>, Vec<&'static str>), LayoutError>;

    fn new_store<'id>(&self) -> Self::Store<'id> {
        EmbeddingStore::default()
    }

    fn finalize_pass<'id, D: EffectDialect + 'id, E: 'id>(
        &self,
        hierarchy: Hierarchy<'id>,
        store: Self::Store<'id>,
        _effects: Effects<'id, D, E>,
    ) -> Self::Output<'id, D, E> {
        let EmbeddingStore { layout, names } = store;
        let layout = layout.solve(&hierarchy, Tolerance::default())?;
        Ok((layout, names))
    }
}

/// Layout terms lower into the embedded store and solve as usual.
#[test]
fn embedded_store_solves_layout() {
    EmbeddingHost.scope(|mut pass, mut effects: NoEffects| {
        markers!(pass; root => root_ref, child => child_ref);
        pass.cx(&mut effects, |mut cx| {
            cx.store_mut().names.push("tree");
            let child = align().mark(child);
            frame(240, 120).mark(root).child(child).lower(&mut cx);
        });
        let nodes = [root_ref, child_ref].map(|m| pass.marked_node(m).expect("node"));
        let (layout, names) = pass.finalize(effects).expect("layout");
        let [root, child] = nodes.map(|id| layout.get(id));
        assert_matches_aabb!(root => [0., 0., 240., 120.]);
        assert_matches_aabb!(child => [0., 0., 240., 120.]);
        assert_eq!(names, ["tree"]);
    });
}
