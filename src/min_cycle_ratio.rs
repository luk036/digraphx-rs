//! Minimum cost-to-time ratio cycle algorithms.
//!
//! This module is the Rust port of `digraphx/min_cycle_ratio.hpp`. The cycle
//! ratio of a cycle $C$ is
//!
//! $$ r(C) = \frac{\sum_{e \in C} c(e)}{\sum_{e \in C} t(e)}, $$
//!
//! and the minimum cycle ratio problem asks for $\min_{C \subseteq G} r(C)$.
//! It is solved as a maximum parametric problem with edge distance
//! $c(e) - r\,t(e)$: the largest feasible $r$ is exactly the minimum ratio.
//!
//! # Example
//!
//! ```rust
//! use std::collections::HashMap;
//! use digraphx_rs::{graph_from_edges, min_cycle_ratio};
//!
//! // Edge weight is the cost; every edge takes unit time.
//! let graph = graph_from_edges(&[(0u32, 1u32, 5.0), (1, 0, 1.0)]);
//! let mut dist: HashMap<u32, f64> = [(0, 0.0), (1, 0.0)].into();
//! let mut r = 100.0;
//! let cycle = min_cycle_ratio(&graph, &mut r, |w: &f64| *w, |_: &f64| 1.0, &mut dist);
//! assert!(!cycle.is_empty());
//! assert!((r - 3.0).abs() < 1e-9);
//! ```

use std::collections::HashMap;
use std::hash::Hash;
use std::ops::Add;
use std::ops::Div;
use std::ops::Mul;
use std::ops::Sub;

use crate::parametric::{MaxParametricSolver, ParametricAPI};
use crate::Graph;
use crate::Zero;

/// Numeric type usable as both a cycle-ratio value and an edge distance.
///
/// Besides the arithmetic a ratio needs, the trait supplies the value used for
/// a cycle whose total time is zero. Such a cycle has no finite ratio, so the
/// value must never beat a finite incumbent (it maps to $+\infty$).
pub trait CostTimeRatio:
    Copy
    + Add<Output = Self>
    + Sub<Output = Self>
    + Mul<Output = Self>
    + Div<Output = Self>
    + PartialOrd
    + Zero
{
    /// The ratio of a zero-time cycle ($+\infty$ for floats).
    fn unbounded_ratio() -> Self;
}

impl CostTimeRatio for f32 {
    #[inline]
    fn unbounded_ratio() -> Self {
        f32::INFINITY
    }
}

impl CostTimeRatio for f64 {
    #[inline]
    fn unbounded_ratio() -> Self {
        f64::INFINITY
    }
}

impl<T> CostTimeRatio for num::rational::Ratio<T>
where
    T: num::Integer + Clone + Copy + num::Bounded,
{
    #[inline]
    fn unbounded_ratio() -> Self {
        num::rational::Ratio::new(<T as num::Bounded>::max_value(), T::one())
    }
}

/// Parametric API over `(cost, time)` columns extracted from an edge weight.
///
/// `distance(r, w)` is $c(w) - r\,t(w)$ and `zero_cancel(cycle)` is
/// $\sum c / \sum t$. This mirrors the C++ `digraph_detail::CostTimeAPI`.
pub struct CostTimeAPI<FC, FT> {
    get_cost: FC,
    get_time: FT,
}

impl<FC, FT> CostTimeAPI<FC, FT> {
    /// Build a cost/time parametric API from two extractors.
    #[inline]
    pub fn new(get_cost: FC, get_time: FT) -> Self {
        CostTimeAPI { get_cost, get_time }
    }
}

impl<W, FC, FT> ParametricAPI<W> for CostTimeAPI<FC, FT>
where
    W: CostTimeRatio,
    FC: Fn(&W) -> W,
    FT: Fn(&W) -> W,
{
    #[inline]
    fn distance(&self, ratio: &W, weight: &W) -> W {
        (self.get_cost)(weight) - *ratio * (self.get_time)(weight)
    }

    fn zero_cancel(&self, cycle: &[W]) -> W {
        let mut total_cost = W::zero();
        let mut total_time = W::zero();
        for weight in cycle {
            total_cost = total_cost + (self.get_cost)(weight);
            total_time = total_time + (self.get_time)(weight);
        }
        if total_time == W::zero() {
            W::unbounded_ratio()
        } else {
            total_cost / total_time
        }
    }
}

/// Minimum cycle ratio solver.
///
/// Generic over any graph type implementing [`Graph`]. `get_cost` and
/// `get_time` map a stored edge weight to its cost and time columns.
pub struct MinCycleRatioSolver<'a, G: Graph, FC, FT> {
    solver: MaxParametricSolver<'a, G, CostTimeAPI<FC, FT>>,
}

impl<'a, G, FC, FT> MinCycleRatioSolver<'a, G, FC, FT>
where
    G: Graph,
    G::Weight: CostTimeRatio,
    G::Node: Copy + Eq + Hash,
    FC: Fn(&G::Weight) -> G::Weight,
    FT: Fn(&G::Weight) -> G::Weight,
{
    /// Create a new minimum cycle ratio solver.
    pub fn new(graph: &'a G, get_cost: FC, get_time: FT) -> Self {
        MinCycleRatioSolver {
            solver: MaxParametricSolver::new(graph, CostTimeAPI::new(get_cost, get_time)),
        }
    }

    /// Run the solver.
    ///
    /// `r0` is the initial (typically large) ratio estimate and is updated in
    /// place to the minimum cycle ratio. Returns the critical cycle.
    pub fn run(
        &mut self,
        dist: &mut HashMap<G::Node, G::Weight>,
        r0: &mut G::Weight,
    ) -> Vec<G::Weight> {
        self.solver.run(dist, r0)
    }
}

/// Find the minimum cost-to-time ratio cycle.
///
/// Functional counterpart of [`MinCycleRatioSolver::run`], mirroring the C++
/// `min_cycle_ratio` free function. `r0` is updated in place to the minimum
/// ratio; the critical cycle is returned (empty when there is no cycle).
pub fn min_cycle_ratio<G, FC, FT>(
    graph: &G,
    r0: &mut G::Weight,
    get_cost: FC,
    get_time: FT,
    dist: &mut HashMap<G::Node, G::Weight>,
) -> Vec<G::Weight>
where
    G: Graph,
    G::Weight: CostTimeRatio,
    G::Node: Copy + Eq + Hash,
    FC: Fn(&G::Weight) -> G::Weight,
    FT: Fn(&G::Weight) -> G::Weight,
{
    let mut solver = MinCycleRatioSolver::new(graph, get_cost, get_time);
    solver.run(dist, r0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph_from_edges;

    #[test]
    fn test_min_mean_cycle() {
        // Cycle 0->1->2->0 has mean weight 1/3; 0->2->0 has mean 6/2 = 3.
        let graph = graph_from_edges(&[(0u32, 1u32, 1.0f64), (1, 2, 1.0), (2, 0, -3.0)]);
        let mut dist: HashMap<u32, f64> = [(0, 0.0), (1, 0.0), (2, 0.0)].into();
        let mut r = 100.0;
        let cycle = min_cycle_ratio(&graph, &mut r, |w: &f64| *w, |_: &f64| 1.0, &mut dist);
        assert!(!cycle.is_empty());
        assert!((r - (-1.0 / 3.0)).abs() < 1e-9, "r = {r}");
    }

    #[test]
    fn test_min_cost_to_time_ratio() {
        // 0 -> 1: cost 5, time 2; 1 -> 0: cost 1, time 2
        let graph = graph_from_edges(&[(0u32, 1u32, 5.0f64), (1, 0, 1.0)]);
        let mut dist: HashMap<u32, f64> = [(0, 0.0), (1, 0.0)].into();
        let mut r = 100.0;
        let cycle = min_cycle_ratio(&graph, &mut r, |w: &f64| *w, |_: &f64| 2.0, &mut dist);
        assert!(!cycle.is_empty());
        assert!((r - 1.5).abs() < 1e-9, "r = {r}");
    }

    #[test]
    fn test_no_cycle() {
        let graph = graph_from_edges(&[(0u32, 1u32, 1.0f64)]);
        let mut dist: HashMap<u32, f64> = [(0, 0.0), (1, 0.0)].into();
        let mut r = 100.0;
        let cycle = min_cycle_ratio(&graph, &mut r, |w: &f64| *w, |_: &f64| 1.0, &mut dist);
        assert!(cycle.is_empty());
        assert_eq!(r, 100.0);
    }

    #[test]
    fn test_solver_matches_free_function() {
        let graph = graph_from_edges(&[(0u32, 1u32, 4.0f64), (1, 0, 2.0)]);
        let mut dist: HashMap<u32, f64> = [(0, 0.0), (1, 0.0)].into();
        let mut solver = MinCycleRatioSolver::new(&graph, |w: &f64| *w, |_: &f64| 1.0);
        let mut r = 100.0;
        let cycle = solver.run(&mut dist, &mut r);
        assert!(!cycle.is_empty());
        assert!((r - 3.0).abs() < 1e-9);
    }

    #[test]
    fn test_min_cycle_ratio_rational() {
        use num::rational::Ratio;

        let one = Ratio::new(1, 1);
        let graph = graph_from_edges(&[
            (0u32, 1u32, Ratio::new(1, 1)),
            (1, 2, Ratio::new(1, 1)),
            (2, 0, Ratio::new(-3, 1)),
        ]);
        let mut dist: HashMap<u32, Ratio<i32>> = [(0, one), (1, one), (2, one)].into();
        let mut r = Ratio::new(100, 1);
        let cycle = min_cycle_ratio(
            &graph,
            &mut r,
            |w: &Ratio<i32>| *w,
            |_: &Ratio<i32>| one,
            &mut dist,
        );
        assert!(!cycle.is_empty());
        assert_eq!(r, Ratio::new(-1, 3));
    }
}
