//! Minimum parametric network problem solver with constraints.
//!
//! This module is the Rust port of `digraphx/min_parametric_q.hpp`. It solves
//!
//! $$ \min\; r \quad \text{s.t.} \quad
//!    d\[v\] - d\[u\] \le w_r(u,v)\ \forall (u,v) \in E, $$
//!
//! where every distance update is additionally gated by an `update_ok`
//! predicate. The search alternates between predecessor and successor
//! relaxation; that is what lets the constrained solver escape the corner
//! where one direction alone keeps re-finding the same cycle.
//!
//! # Example
//!
//! ```rust
//! use std::collections::HashMap;
//! use digraphx_rs::{graph_from_edges, min_parametric};
//!
//! let graph = graph_from_edges(&[(0u32, 1u32, 7.0), (1, 2, 3.0), (2, 0, 2.0)]);
//! let mut dist: HashMap<u32, f64> = [(0, 0.0), (1, 0.0), (2, 0.0)].into();
//!
//! let (ratio, cycle) = min_parametric(
//!     &graph,
//!     0.0,
//!     |r: &f64, w: &f64| *w - *r,
//!     |cycle: &[f64]| cycle.iter().sum::<f64>() / cycle.len() as f64,
//!     &mut dist,
//!     |_, _| true,
//!     false,
//! );
//! assert_eq!(ratio, 0.0);
//! assert!(cycle.is_empty());
//! ```

use std::collections::HashMap;
use std::hash::Hash;
use std::ops::Add;
use std::ops::Sub;

use crate::parametric::{CallbackAPI, ParametricAPI};
use crate::Graph;
use crate::NegCycleFinderQ;
use crate::Zero;

/// Interface for the constrained minimum parametric problem.
///
/// The method set is identical to [`ParametricAPI`]; the alias keeps the
/// ported names (`MinParametricAPI`) available and documents intent.
pub use crate::parametric::ParametricAPI as MinParametricAPI;

/// Minimum parametric solver with constraint support.
///
/// Alternates predecessor and successor Howard searches, gating every distance
/// update through `update_ok`. Generic over any graph type implementing
/// [`Graph`].
pub struct MinParametricSolver<'a, G: Graph, P> {
    graph: &'a G,
    omega: P,
    ncf: NegCycleFinderQ<'a, G>,
    reverse: bool,
}

impl<'a, G, P> MinParametricSolver<'a, G, P>
where
    G: Graph,
    G::Weight: Add<Output = G::Weight> + Sub<Output = G::Weight> + PartialOrd + Copy + Zero,
    G::Node: Copy + Eq + Hash,
    P: ParametricAPI<G::Weight>,
{
    /// Create a new constrained minimum parametric solver.
    pub fn new(graph: &'a G, omega: P) -> Self {
        MinParametricSolver {
            graph,
            omega,
            ncf: NegCycleFinderQ::new(graph),
            reverse: true,
        }
    }

    /// Return a reference to the underlying graph.
    #[inline]
    pub fn graph(&self) -> &'a G {
        self.graph
    }

    /// Run the constrained search.
    ///
    /// `ratio` is the initial parameter value and is updated in place to the
    /// best value found. Returns the final ratio and the critical cycle.
    /// If `pick_one_only` is `true`, each round stops after the first
    /// improving cycle.
    pub fn run<U>(
        &mut self,
        dist: &mut HashMap<G::Node, G::Weight>,
        ratio: &mut G::Weight,
        update_ok: U,
        pick_one_only: bool,
    ) -> (G::Weight, Vec<G::Weight>)
    where
        U: Fn(&G::Weight, &G::Weight) -> bool,
    {
        let mut ratio_best = *ratio;
        let mut cycle_best: Vec<G::Weight> = Vec::new();
        let mut cycle: Vec<G::Weight> = Vec::new();

        loop {
            let current = ratio_best;
            let omega = &self.omega;
            let ncf = &mut self.ncf;
            let get_weight = |w: &G::Weight| omega.distance(&current, w);

            // One alternating round.  The generator borrows `ncf` and `dist`
            // mutably while `omega` is borrowed immutably, so the round is
            // scoped to its own block.
            if self.reverse {
                for ci in ncf.howard_succ(&mut *dist, get_weight, &update_ok) {
                    let ri = omega.zero_cancel(&ci);
                    if ri > ratio_best {
                        ratio_best = ri;
                        cycle_best = ci;
                        if pick_one_only {
                            break;
                        }
                    }
                }
            } else {
                for ci in ncf.howard_pred(&mut *dist, get_weight, &update_ok) {
                    let ri = omega.zero_cancel(&ci);
                    if ri > ratio_best {
                        ratio_best = ri;
                        cycle_best = ci;
                        if pick_one_only {
                            break;
                        }
                    }
                }
            }
            self.reverse = !self.reverse;

            if ratio_best <= *ratio {
                break;
            }
            cycle = cycle_best.clone();
            *ratio = ratio_best;
        }

        (*ratio, cycle)
    }
}

/// Solve a constrained minimum parametric problem from a callback pair.
///
/// This is the functional counterpart of [`MinParametricSolver::run`] and
/// mirrors the C++ `min_parametric` free function.
///
/// `distance(ratio, weight)` computes the effective edge distance at the
/// current parameter; `zero_cancel(cycle)` computes the ratio of a cycle;
/// `update_ok(old, new)` gates every distance update.
#[allow(clippy::type_complexity)]
pub fn min_parametric<G, D, Z, U>(
    graph: &G,
    ratio: G::Weight,
    distance: D,
    zero_cancel: Z,
    dist: &mut HashMap<G::Node, G::Weight>,
    update_ok: U,
    pick_one_only: bool,
) -> (G::Weight, Vec<G::Weight>)
where
    G: Graph,
    G::Weight: Add<Output = G::Weight> + Sub<Output = G::Weight> + PartialOrd + Copy + Zero,
    G::Node: Copy + Eq + Hash,
    D: Fn(&G::Weight, &G::Weight) -> G::Weight,
    Z: Fn(&[G::Weight]) -> G::Weight,
    U: Fn(&G::Weight, &G::Weight) -> bool,
{
    let omega = CallbackAPI::new(distance, zero_cancel);
    let mut solver = MinParametricSolver::new(graph, omega);
    let mut r = ratio;
    solver.run(dist, &mut r, update_ok, pick_one_only)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph_from_edges;

    fn mean_ratio(cycle: &[f64]) -> f64 {
        cycle.iter().sum::<f64>() / cycle.len() as f64
    }

    #[test]
    fn test_min_parametric_no_negative_cycle() {
        let graph = graph_from_edges(&[
            (0u32, 1u32, 7.0f64),
            (0, 2, 5.0),
            (1, 0, 0.0),
            (1, 2, 3.0),
            (2, 1, 1.0),
            (2, 0, 2.0),
        ]);
        let mut dist: HashMap<u32, f64> = [(0, 0.0), (1, 0.0), (2, 0.0)].into();
        let (ratio, cycle) = min_parametric(
            &graph,
            0.0,
            |r: &f64, w: &f64| *w - *r,
            mean_ratio,
            &mut dist,
            |_, _| true,
            false,
        );
        assert_eq!(ratio, 0.0);
        assert!(cycle.is_empty());
    }

    #[test]
    fn test_min_parametric_pick_one_only() {
        let graph = graph_from_edges(&[(0u32, 1u32, 1.0f64), (1, 2, 1.0), (2, 0, -3.0)]);
        let mut dist: HashMap<u32, f64> = [(0, 0.0), (1, 0.0), (2, 0.0)].into();
        let (ratio, cycle) = min_parametric(
            &graph,
            0.0,
            |r: &f64, w: &f64| *w - *r,
            mean_ratio,
            &mut dist,
            |_, _| true,
            true,
        );
        // All cycle ratios are negative, so nothing improves on r = 0.
        assert_eq!(ratio, 0.0);
        assert!(cycle.is_empty());
    }

    #[test]
    fn test_min_parametric_restrictive_update_ok() {
        let graph = graph_from_edges(&[(0u32, 1u32, 1.0f64), (1, 2, 1.0), (2, 0, -3.0)]);
        let mut dist: HashMap<u32, f64> = [(0, 0.0), (1, 0.0), (2, 0.0)].into();
        let (ratio, cycle) = min_parametric(
            &graph,
            0.0,
            |r: &f64, w: &f64| *w - *r,
            mean_ratio,
            &mut dist,
            |_, _| false,
            false,
        );
        assert_eq!(ratio, 0.0);
        assert!(cycle.is_empty());
    }

    #[test]
    fn test_min_parametric_solver_improves_ratio() {
        // With distance = r - w (the sign convention that lets the minimum
        // problem raise r), start below the mean cycle ratio; the solver
        // raises r to that ratio.
        let graph = graph_from_edges(&[(0u32, 1u32, 1.0f64), (1, 2, 1.0), (2, 0, 1.0)]);
        let mut dist: HashMap<u32, f64> = [(0, 0.0), (1, 0.0), (2, 0.0)].into();
        let api = CallbackAPI::new(|r: &f64, w: &f64| *r - *w, mean_ratio as fn(&[f64]) -> f64);
        let mut solver = MinParametricSolver::new(&graph, api);
        let mut ratio = 0.0;
        let (r, cycle) = solver.run(&mut dist, &mut ratio, |_, _| true, false);
        assert!((r - 1.0).abs() < 1e-9, "r = {r}");
        assert!(!cycle.is_empty());
    }

    #[test]
    fn test_zero_cost_self_loop_does_not_poison_the_policy_graph() {
        // A zero-cost self loop must not be installed as the policy edge after
        // the node distance was already improved on an earlier edge. With the
        // old stale-`du` relaxation the self loop looked improving, entered
        // the policy graph, and tripped the negativity debug assertion.
        let graph = graph_from_edges(&[
            (0u32, 0u32, 0.0f64),
            (0, 1, 1.0),
            (1, 1, 0.0),
            (1, 2, 1.0),
            (2, 2, 0.0),
            (2, 0, 1.0),
        ]);
        let mut dist: HashMap<u32, f64> = [(0, 0.0), (1, 0.0), (2, 0.0)].into();
        let api = CallbackAPI::new(|r: &f64, w: &f64| *r - *w, mean_ratio as fn(&[f64]) -> f64);
        let mut solver = MinParametricSolver::new(&graph, api);
        let mut ratio = 0.0;
        let (r, _cycle) = solver.run(&mut dist, &mut ratio, |_, _| true, false);
        assert!((r - 1.0).abs() < 1e-9, "r = {r}");
    }

    #[test]
    fn test_stateful_gate_sees_the_current_source_distance() {
        // The gate records the old distance it is shown. A stale relaxation
        // would replay an old value after the same node was improved earlier
        // in the pass.
        use std::cell::RefCell;
        use std::rc::Rc;

        let graph =
            graph_from_edges(&[(0u32, 1u32, 1.0f64), (0, 2, 2.0), (1, 2, 1.0), (2, 0, 1.0)]);
        let mut dist: HashMap<u32, f64> = [(0, 0.0), (1, 0.0), (2, 0.0)].into();
        let seen = Rc::new(RefCell::new(Vec::new()));
        let seen_gate = Rc::clone(&seen);
        let api = CallbackAPI::new(|r: &f64, w: &f64| *r - *w, mean_ratio as fn(&[f64]) -> f64);
        let mut solver = MinParametricSolver::new(&graph, api);
        let mut ratio = 0.0;
        let (r, _cycle) = solver.run(
            &mut dist,
            &mut ratio,
            move |old: &f64, _new: &f64| {
                seen_gate.borrow_mut().push(*old);
                true
            },
            false,
        );
        // No gate observation may be below the initial zero distance.
        assert!(seen.borrow().iter().all(|old| *old >= 0.0));
        assert!(r >= 0.0);
    }
}
