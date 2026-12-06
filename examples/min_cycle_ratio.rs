//! Minimum cost-to-time ratio cycle.
//!
//! Demonstrates the free function port of `digraphx/min_cycle_ratio.hpp`
//! (the functional counterpart of `MinCycleRatioSolver`).

use std::collections::HashMap;

use digraphx_rs::graph_from_edges;
use digraphx_rs::min_cycle_ratio;

fn main() {
    // Edge weight is the cost; every edge takes unit time.
    let graph = graph_from_edges(&[(0u32, 1u32, 5.0f64), (1, 0, 1.0)]);
    let mut dist: HashMap<u32, f64> = [(0, 0.0), (1, 0.0)].into();
    let mut ratio = 100.0;

    let cycle = min_cycle_ratio(&graph, &mut ratio, |w| *w, |_| 1.0, &mut dist);
    println!(
        "minimum cycle ratio = {ratio} (cycle length {})",
        cycle.len()
    );
    assert!((ratio - 3.0).abs() < 1e-9);
}
