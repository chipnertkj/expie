//! Tests for the identity of places in a tree of terms.

use expie_elab::{
    EffectDialect, Effects, Hierarchy, Host, NoEffects, PassCx, StableId, Term, TermIter,
    term_prelude::*, trait_prelude::*,
};

/// Host that outputs the names and identities of [`Probe`]s.
struct ProbeHost;

impl Host for ProbeHost {
    type Store<'id> = Vec<(&'static str, StableId)>;
    type Output<'id, D: EffectDialect + 'id, E: 'id> = Self::Store<'id>;

    fn new_store<'id>(&self) -> Self::Store<'id> {
        Vec::new()
    }

    fn finalize_pass<'id, D: EffectDialect + 'id, E: 'id>(
        &self,
        _hierarchy: Hierarchy<'id>,
        store: Self::Store<'id>,
        _effects: Effects<D, E>,
    ) -> Self::Output<'id, D, E> {
        store
    }
}

/// Term that records its identity.
struct Probe(&'static str);

impl<'id, D: EffectDialect, E> Term<'id, ProbeHost, D, E> for Probe {
    fn lower(self, cx: &mut PassCx<'id, '_, '_, ProbeHost, D, E>) {
        let Self(name) = self;
        let id = cx.stable_id();
        cx.store_mut().push((name, id));
    }
}

/// Term that registers a node around its child.
struct Wrapper<C>(C);

impl<'id, D: EffectDialect, E, C: Term<'id, ProbeHost, D, E>> Term<'id, ProbeHost, D, E>
    for Wrapper<C>
{
    fn lower(self, cx: &mut PassCx<'id, '_, '_, ProbeHost, D, E>) {
        let Self(child) = self;
        cx.register(None, |cx, _| child.lower(cx));
    }
}

/// Identities recorded in a single pass.
struct Ids {
    /// Name and identity of each probe.
    probes: Vec<(&'static str, StableId)>,
}

impl Ids {
    /// Lower `term`, checking that every identity is unique.
    fn of(term: impl for<'id> Term<'id, ProbeHost, !, !>) -> Self {
        let probes = ProbeHost.scope(|mut pass, mut effects: NoEffects| {
            pass.cx(&mut effects, |mut cx| term.lower(&mut cx));
            pass.finalize(effects)
        });
        for (index, (name, id)) in probes.iter().enumerate() {
            let same = probes[..index].iter().find(|(_, other)| other == id);
            assert!(same.is_none(), "{name} has the same identity as {same:?}");
        }
        Self { probes }
    }

    /// Get the identity of the probe called `name`.
    fn get(&self, name: &str) -> StableId {
        let mut probes = self.probes.iter();
        let (_, id) = probes.find(|(probe, _)| *probe == name).expect("probe");
        *id
    }
}

/// Create a tuple of two probes, similarly to a reusable component.
const fn pair(a: &'static str, b: &'static str) -> (Probe, Probe) {
    (Probe(a), Probe(b))
}

#[test]
fn passes_repeat_identities() {
    let tree = || (pair("a", "b"), vec![pair("c", "d"), pair("e", "f")]);
    assert_eq!(Ids::of(tree()).probes, Ids::of(tree()).probes);
}

#[test]
fn hidden_terms_keep_their_position() {
    let tree = |shown: bool| (shown.then(|| pair("a", "b")), pair("c", "d"));
    let [shown, hidden] = [true, false].map(|shown| Ids::of(tree(shown)));
    assert_eq!(shown.get("c"), hidden.get("c"));
    assert_eq!(shown.get("d"), hidden.get("d"));
}

#[test]
fn wrappers_keep_identities() {
    let plain = Ids::of((Probe("a"), pair("b", "c")));
    let wrapped = Ids::of((Wrapper(Probe("a")), Wrapper(Wrapper(pair("b", "c")))));
    assert_eq!(plain.probes, wrapped.probes);
}

#[test]
fn collections_change_identities_along_with_their_length() {
    let tree = |names: &[&'static str]| names.iter().copied().map(Probe).collect::<Vec<_>>();
    let long = Ids::of(tree(&["a", "b", "c"]));
    let short = Ids::of(tree(&["b", "c"]));
    for (_, id) in &short.probes {
        assert!(long.probes.iter().all(|(_, other)| other != id));
    }
}

#[test]
fn all_collections_give_items_identities() {
    let vec = Ids::of(vec![Probe("a"), Probe("b")]);
    let array = Ids::of([Probe("a"), Probe("b")]);
    let iter = Ids::of(TermIter(["a", "b"].map(Probe)));
    assert_eq!(vec.probes, array.probes);
    assert_eq!(vec.probes, iter.probes);
}

/// Create a keyed pair for each name, using the name as the key.
fn keyed_pairs(names: &[&'static str]) -> impl for<'id> Term<'id, ProbeHost, !, !> {
    each(
        names.to_vec(),
        |name| *name,
        |name| Wrapper((Probe(name), ())),
    )
}

#[test]
fn keyed_items_keep_identities_when_moved() {
    let before = Ids::of((Probe("other"), keyed_pairs(&["a", "b", "c"])));
    let after = Ids::of((Probe("other"), keyed_pairs(&["c", "new", "a"])));
    assert_eq!(before.get("a"), after.get("a"));
    assert_eq!(before.get("c"), after.get("c"));
}

#[test]
fn keys_are_separate_in_each_collection() {
    let both = Ids::of((keyed_pairs(&["a", "b"]), keyed_pairs(&["a", "b"])));
    assert_eq!(both.probes.len(), 4);
}

#[test]
fn repeated_keys_have_different_identities() {
    let ids = Ids::of(keyed_pairs(&["a", "a", "b", "a"]));
    let once = Ids::of(keyed_pairs(&["b", "a"]));
    assert_eq!(ids.get("a"), once.get("a"));
    assert_eq!(ids.get("b"), once.get("b"));
}

#[test]
fn global_keys_keep_identities_anywhere_in_the_tree() {
    let moved = || global_key("moved", pair("a", "b"));
    let left = Ids::of((
        (moved(), Probe("left")),
        Probe("right"),
        keyed("moved", Probe("c")),
    ));
    let right = Ids::of((Probe("left"), vec![(Probe("right"), Wrapper(moved()))]));
    assert_eq!(left.get("a"), right.get("a"));
    assert_eq!(left.get("b"), right.get("b"));
}

#[test]
fn repeated_global_keys_have_different_identities() {
    let shown = || global_key("same", pair("a", "b"));
    assert_eq!(Ids::of((shown(), shown())).probes.len(), 4);
}
