//! Verify [`LayoutStore::harvest_session`] copies solver binds into knowns.
//!
//! [`LayoutStore::harvest_session`]: expie_layout::LayoutStore::harvest_session

use std::assert_matches;

use expie_elab::{NoEffects, trait_prelude::*};
use expie_layout::{
    AabbSlot, LayoutHost, LayoutPass as _, LayoutVar, ProtocolSlot, primitive::Float,
};
use expie_solver::{LinearEq, LinearEqTerm, Seed, SolveSession, Tolerance};

/// Seeded `take` size plus `give = take` must harvest both slots as known.
#[test]
fn harvest_give_from_take_eq() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        pass.cx(&mut effects, |mut cx| {
            cx.register(None, |cx, node| {
                let take = LayoutVar::size_take(node).horizontal;
                let give = LayoutVar::size_give(node).horizontal;
                // take = 100
                cx.push_constraint(Seed::authorative(take, 100.));
                // 0 = take - give
                cx.push_constraint(LinearEq::zero_with([
                    LinearEqTerm::new(take),
                    -LinearEqTerm::new(give),
                ]));

                let store = cx.store_mut();
                let tolerance = Tolerance::<Float>::default();
                // seed session
                // in real deferred run we do mem::take not to_vec
                let mut session =
                    SolveSession::new(store.system().to_vec(), tolerance).expect("session");
                // propagate to fixpoint
                session.propagate(tolerance).expect("propagate");
                // harvest into knowns
                store
                    .harvest_session(&mut session, tolerance)
                    .expect("harvest");
                // verify we have both
                let take_hsize = store.known_slot(node, ProtocolSlot::Take(AabbSlot::Hsize));
                let give_hsize = store.known_slot(node, ProtocolSlot::Give(AabbSlot::Hsize));
                assert_matches!(take_hsize, Some(100.));
                assert_matches!(give_hsize, Some(100.));
            });
        });
    });
}
