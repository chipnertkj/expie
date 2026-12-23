//! Tests for mapping between effect types.

use expie_elab::{EffectDialect, Effects, Hierarchy, Host, PassCx, Term, trait_prelude::*};

/// Host that outputs the effects of a pass.
struct EffectHost;

impl Host for EffectHost {
    type Store<'id> = ();
    type Output<'id, D: EffectDialect + 'id, E: 'id> = Effects<D, E>;

    fn new_store<'id>(&self) -> Self::Store<'id> {}

    fn finalize_pass<'id, D: EffectDialect + 'id, E: 'id>(
        &self,
        _hierarchy: Hierarchy<'id>,
        _store: Self::Store<'id>,
        effects: Effects<D, E>,
    ) -> Self::Output<'id, D, E> {
        effects
    }
}

/// Dialect that stores effects by value.
struct Values;

impl EffectDialect for Values {
    type Binding<E> = E;

    fn map_effect<Old, New, F>(binding: Self::Binding<Old>, map: F) -> Self::Binding<New>
    where
        F: Clone + Fn(Old) -> New,
    {
        map(binding)
    }
}

/// Term that pushes its value as an effect.
struct Emit<E>(E);

impl<'id, E> Term<'id, EffectHost, Values, E> for Emit<E> {
    fn lower(self, cx: &mut PassCx<'id, '_, '_, EffectHost, Values, E>) {
        let Self(effect) = self;
        cx.push_effect(effect);
    }
}

/// Dialect that stores callbacks which return effects.
struct Callbacks;

impl EffectDialect for Callbacks {
    type Binding<E> = Box<dyn Fn(u8) -> E>;

    fn map_effect<Old, New, F>(binding: Self::Binding<Old>, map: F) -> Self::Binding<New>
    where
        Old: 'static,
        New: 'static,
        F: Clone + Fn(Old) -> New + 'static,
    {
        Box::new(move |input| map(binding(input)))
    }
}

/// Term that pushes a callback which doubles its input.
struct Double;

impl<'id> Term<'id, EffectHost, Callbacks, u8> for Double {
    fn lower(self, cx: &mut PassCx<'id, '_, '_, EffectHost, Callbacks, u8>) {
        cx.push_effect(Box::new(|input| input * 2));
    }
}

#[test]
fn nested_terms_map_effects_outwards() {
    let effects = EffectHost.scope(|mut pass, mut effects| {
        let inner = Emit(2_u8).map_effect(|value| u32::from(value) * 10);
        let term = (
            inner.map_effect(|value| format!("inner {value}")),
            Emit(String::from("outer")),
        );
        pass.cx(&mut effects, |mut cx| term.lower(&mut cx));
        pass.finalize(effects).into_vec()
    });
    assert_eq!(effects, ["inner 20", "outer"]);
}

#[test]
fn mapped_callbacks_are_called_after_the_pass() {
    let callbacks = EffectHost.scope(|mut pass, mut effects| {
        let term = Double.map_effect(|value| format!("doubled to {value}"));
        pass.cx(&mut effects, |mut cx| term.lower(&mut cx));
        pass.finalize(effects).into_vec()
    });
    assert_eq!(callbacks[0](4), "doubled to 8");
}
