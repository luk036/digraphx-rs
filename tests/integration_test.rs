//! Integration tests for digraphx-rs using generic graph containers.

use digraphx_rs::graph_from_edges;
use digraphx_rs::parametric::{MaxParametricSolver, ParametricAPI};
use digraphx_rs::NegCycleFinder;
use std::collections::HashMap;

fn has_neg_cycle<G>(ncf: &mut NegCycleFinder<'_, G>, dist: &mut HashMap<G::Node, G::Weight>) -> bool
where
    G: digraphx_rs::Graph,
    G::Weight: std::ops::Add<Output = G::Weight> + PartialOrd + Copy + digraphx_rs::Zero,
    G::Node: Copy + Eq + std::hash::Hash,
{
    ncf.howard(dist, |w| *w).into_iter().next().is_some()
}

#[test]
fn test_neg_cycle_hashmap_string() {
    let mut graph: HashMap<&str, HashMap<&str, i32>> = HashMap::new();
    graph.insert("a", [("b", 1), ("c", 1)].into());
    graph.insert("b", [("c", 1)].into());
    graph.insert("c", [("a", -3)].into());

    let mut ncf = NegCycleFinder::new(&graph);
    let mut dist: HashMap<&str, i32> = [("a", 0), ("b", 0), ("c", 0)].into();
    assert!(has_neg_cycle(&mut ncf, &mut dist));
}

#[test]
fn test_neg_cycle_graph_from_edges() {
    let graph = graph_from_edges(&[(0u32, 1u32, 1i32), (1, 2, 1), (2, 0, -3)]);
    let mut ncf = NegCycleFinder::new(&graph);
    let mut dist: HashMap<u32, i32> = [(0, 0), (1, 0), (2, 0)].into();
    assert!(has_neg_cycle(&mut ncf, &mut dist));
}

#[test]
fn test_no_neg_cycle_integration() {
    let graph = graph_from_edges(&[(0u32, 1u32, 1i32), (1, 2, 1), (2, 0, 1)]);
    let mut ncf = NegCycleFinder::new(&graph);
    let mut dist: HashMap<u32, i32> = [(0, 0), (1, 0), (2, 0)].into();
    assert!(!has_neg_cycle(&mut ncf, &mut dist));
}

#[test]
fn test_parametric_solver_integration() {
    struct MinCycle;

    impl ParametricAPI<i32> for MinCycle {
        fn distance(&self, r: &i32, w: &i32) -> i32 {
            *w - *r
        }
        fn zero_cancel(&self, cycle: &[i32]) -> i32 {
            cycle.iter().sum::<i32>() / cycle.len() as i32
        }
    }

    let graph = graph_from_edges(&[
        (0i32, 1i32, 5i32),
        (0, 2, 1),
        (1, 0, 1),
        (1, 2, 1),
        (2, 1, 1),
        (2, 0, 1),
    ]);
    let mut solver = MaxParametricSolver::new(&graph, MinCycle);
    let mut dist: HashMap<i32, i32> = [(0, 0), (1, 0), (2, 0)].into();
    let mut ratio = 100i32;
    solver.run(&mut dist, &mut ratio);
    assert_eq!(ratio, 1);
}

#[test]
fn test_disconnected_graph() {
    let mut graph: HashMap<i32, HashMap<i32, f64>> = HashMap::new();
    graph.insert(0, [(1, 1.0)].into());
    graph.insert(1, HashMap::new());
    graph.insert(2, HashMap::new());

    let mut ncf = NegCycleFinder::new(&graph);
    let mut dist: HashMap<i32, f64> = [(0, 0.0), (1, 0.0), (2, 0.0)].into();
    assert!(!has_neg_cycle(&mut ncf, &mut dist));
}

#[test]
fn test_complex_graph_multiple_components() {
    let mut graph: HashMap<i32, HashMap<i32, f64>> = HashMap::new();
    graph.insert(0, [(1, 1.0)].into());
    graph.insert(1, [(2, 2.0)].into());
    graph.insert(2, [(3, 3.0)].into());
    graph.insert(3, HashMap::new());

    let mut ncf = NegCycleFinder::new(&graph);
    let mut dist: HashMap<i32, f64> = [(0, 0.0), (1, 0.0), (2, 0.0), (3, 0.0)].into();
    assert!(!has_neg_cycle(&mut ncf, &mut dist));
}

// ---------------------------------------------------------------------------
// Ports of the C++ digraphx-cpp / digraphx-fast public surface
// ---------------------------------------------------------------------------

#[test]
fn test_min_cycle_ratio_integration() {
    let graph = graph_from_edges(&[(0u32, 1u32, 5.0f64), (1, 0, 1.0)]);
    let mut dist: HashMap<u32, f64> = [(0, 0.0), (1, 0.0)].into();
    let mut r = 100.0;
    let cycle = digraphx_rs::min_cycle_ratio(&graph, &mut r, |w| *w, |_| 2.0, &mut dist);
    assert!(!cycle.is_empty());
    assert!((r - 1.5).abs() < 1e-9);
}

#[test]
fn test_min_parametric_integration() {
    let graph = graph_from_edges(&[(0u32, 1u32, 1.0f64), (1, 2, 1.0), (2, 0, 1.0)]);
    let mut dist: HashMap<u32, f64> = [(0, 0.0), (1, 0.0), (2, 0.0)].into();
    let (ratio, _cycle) = digraphx_rs::min_parametric(
        &graph,
        0.0,
        |r: &f64, w: &f64| *r - *w,
        |c: &[f64]| c.iter().sum::<f64>() / c.len() as f64,
        &mut dist,
        |_, _| true,
        false,
    );
    assert!((ratio - 1.0).abs() < 1e-9);
}

#[test]
fn test_css_objectives_integration() {
    use digraphx_rs::css::CssWeight;
    use digraphx_rs::Zero;

    let graph = graph_from_edges(&[
        (0u32, 1u32, CssWeight::cprop(4.0, 1.0)),
        (1, 0, CssWeight::cprop(2.0, 1.0)),
    ]);
    let mut dist: HashMap<u32, CssWeight> = [(0, CssWeight::zero()), (1, CssWeight::zero())].into();
    let mut beta = CssWeight {
        value: 1.0e6,
        cost: 0.0,
        time: 0.0,
    };
    let cycle = digraphx_rs::cprop(&graph, &mut dist, &mut beta);
    assert!(!cycle.is_empty());
    assert!((beta.ratio() - 3.0).abs() < 1e-9);
}

#[test]
fn test_fast_csr_pipeline() {
    use digraphx_rs::fast::{min_cycle_ratio, CSRGraph};

    let mut builder = CSRGraph::<f64>::builder(2);
    builder.add_edge(0, 1, 5.0);
    builder.add_edge(1, 0, 1.0);
    let graph = builder.build();

    let mut dist = vec![0.0; graph.num_nodes];
    let mut r = 100.0;
    let cycle = min_cycle_ratio(
        &graph,
        &mut r,
        |e| graph.weights[e],
        |_| 1.0,
        &mut dist,
        1000,
    );
    assert!(!cycle.is_empty());
    assert!((r - 3.0).abs() < 1e-9);
}
