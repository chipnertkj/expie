//! Lowering and solve benchmarks across shapes of term trees.
//!
//! ```text
//! cargo bench-layout --save-baseline NAME
//! cargo bench-layout --baseline NAME
//! ```

mod fixtures;

use std::{
    hint::black_box,
    time::{Duration, Instant},
};

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use expie_elab::{NoEffects, trait_prelude::*};
use expie_layout::LayoutHost;
use fixtures::{ProfileLowerFn, profiles};
use mimalloc::MiMalloc;

/// Allocator that apps are expected to use.
#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

/// Function that lays out a tree of the given size, and returns the time spent
/// in a single phase.
type TimePhase = fn(ProfileLowerFn, usize) -> Duration;

/// Phases that are measured separately, with their names.
const PHASES: [(&str, TimePhase); 2] = [("lower", time_lower), ("solve", time_solve)];

/// Time building and lowering a tree of size `n`.
fn time_lower(profile: ProfileLowerFn, n: usize) -> Duration {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        let start = Instant::now();
        pass.cx(&mut effects, |mut cx| profile(n, &mut cx));
        start.elapsed()
    })
}

/// Time finalizing the pass for a tree of size `n`.
///
/// # Panics
/// If the layout can not be solved.
fn time_solve(profile: ProfileLowerFn, n: usize) -> Duration {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        pass.cx(&mut effects, |mut cx| profile(n, &mut cx));
        let start = Instant::now();
        let layout = black_box(pass.finalize(effects));
        let elapsed = start.elapsed();
        layout.expect("layout");
        elapsed
    })
}

/// Register one Criterion group per phase and profile.
fn bench_profiles(c: &mut Criterion) {
    for (phase, time) in PHASES {
        for &(name, sizes, profile) in profiles() {
            let mut group = c.benchmark_group(format!("{phase}/{name}"));
            for &n in sizes {
                group.bench_function(BenchmarkId::from_parameter(n), |b| {
                    b.iter_custom(|iters| (0..iters).map(|_| time(profile, n)).sum());
                });
            }
            group.finish();
        }
    }
}

criterion_group! {
    name = benches;
    // Should be short enough to run after each change.
    config = Criterion::default()
        .sample_size(10)
        .warm_up_time(Duration::from_millis(200))
        .measurement_time(Duration::from_millis(500));
    targets = bench_profiles
}
criterion_main!(benches);
