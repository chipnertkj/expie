//! Propagation / solve benchmarks across system-shape profiles.
//!
//! ```text
//! cargo bench-solver --save-baseline NAME
//! cargo bench-solver --baseline NAME
//! ```

mod fixtures;

use criterion::{BatchSize, BenchmarkId, Criterion, criterion_group, criterion_main};
use expie_solver::{System, Tolerance};
use fixtures::profiles;
use mimalloc::MiMalloc;

/// Allocator that apps are expected to use.
#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

/// Problem sizes exercised for each profile.
const SIZES: [usize; 3] = [64, 256, 1024];

/// Register one Criterion group per system-shape profile.
fn bench_profiles(c: &mut Criterion) {
    for &(name, build) in profiles() {
        let mut group = c.benchmark_group(format!("solve/{name}"));
        for n in SIZES {
            group.bench_with_input(BenchmarkId::from_parameter(n), &n, |b, &n| {
                b.iter_batched(
                    || build(n),
                    |system| system.solve(Tolerance::default()),
                    BatchSize::SmallInput,
                );
            });
        }
        group.finish();
    }
}

criterion_group!(benches, bench_profiles);
criterion_main!(benches);
