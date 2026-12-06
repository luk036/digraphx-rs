//! CSR fast path: build a graph and run warm-started minimum cycle ratio.
//!
//! Demonstrates the `fast` module port of the `digraphx-fast` C++ project.

use digraphx_rs::fast::{min_cycle_ratio, CSRGraph};

fn main() {
    let mut builder = CSRGraph::<f64>::builder(3);
    builder.add_edge(0, 1, 1.0);
    builder.add_edge(1, 2, 1.0);
    builder.add_edge(2, 0, 4.0);
    let graph = builder.build();

    let mut dist = vec![0.0; graph.num_nodes];
    let mut ratio = 100.0;
    let cycle = min_cycle_ratio(
        &graph,
        &mut ratio,
        |e| graph.weights[e],
        |_| 1.0,
        &mut dist,
        1000,
    );

    println!(
        "CSR graph: {} nodes, {} edges; min ratio = {ratio}",
        graph.num_nodes, graph.num_edges
    );
    assert!(!cycle.is_empty());
    assert!((ratio - 2.0).abs() < 1e-9);
}
