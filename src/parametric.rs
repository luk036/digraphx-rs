use std::collections::HashMap;
use std::hash::Hash;
use std::ops::Add;
use std::ops::Div;

use crate::Graph;
use crate::NegCycleFinder;
use crate::Zero;

/// Interface for parametric network problems.
///
/// Implementations provide:
/// - `distance(ratio, weight)` — computes the effective edge distance given
///   a parameter `ratio` and the stored edge weight.
/// - `zero_cancel(cycle)` — given a cycle (list of edge weights), computes
///   the ratio value that would make the cycle's total distance zero.
///
/// This is the Rust counterpart of the C++ `ParametricAPI` duck-typed
/// interface (`MaxParametricSolver` / `max_parametric`).
///
/// # Example
///
/// ```rust
/// use digraphx_rs::parametric::ParametricAPI;
///
/// struct MyAPI;
///
/// impl ParametricAPI<i32> for MyAPI {
///     fn distance(&self, ratio: &i32, weight: &i32) -> i32 {
///         *weight - *ratio
///     }
///     fn zero_cancel(&self, cycle: &[i32]) -> i32 {
///         let s: i32 = cycle.iter().sum();
///         s / cycle.len() as i32
///     }
/// }
/// ```
pub trait ParametricAPI<W> {
    /// Compute the effective edge distance given the current ratio $r$.
    ///
    /// $$ d'(w, r) = \text{distance}(w, r) $$
    fn distance(&self, ratio: &W, weight: &W) -> W;

    /// Compute the ratio $r^*$ that makes the cycle's total distance zero.
    ///
    /// $$ \sum_{(u,v) \in C} \text{distance}(w_{uv}, r^*) = 0 $$
    fn zero_cancel(&self, cycle: &[W]) -> W;
}

/// Callback adapter: present a `(distance, zero_cancel)` pair of closures as a
/// [`ParametricAPI`].
///
/// This mirrors the C++ `digraph_detail::CallbackParametricAPI` strategy
/// adapter and lets the functional free functions stay closure-based while the
/// solvers stay trait-based.
///
/// # Example
///
/// ```rust
/// use digraphx_rs::parametric::{CallbackAPI, ParametricAPI};
///
/// let api = CallbackAPI::new(
///     |r: &f64, w: &f64| *w - *r,
///     |cycle: &[f64]| cycle.iter().sum::<f64>() / cycle.len() as f64,
/// );
/// assert_eq!(api.distance(&2.0, &5.0), 3.0);
/// ```
pub struct CallbackAPI<D, Z> {
    distance: D,
    zero_cancel: Z,
}

impl<D, Z> CallbackAPI<D, Z> {
    /// Build a callback-backed parametric API.
    #[inline]
    pub fn new(distance: D, zero_cancel: Z) -> Self {
        CallbackAPI {
            distance,
            zero_cancel,
        }
    }
}

impl<W, D, Z> ParametricAPI<W> for CallbackAPI<D, Z>
where
    D: Fn(&W, &W) -> W,
    Z: Fn(&[W]) -> W,
{
    #[inline]
    fn distance(&self, ratio: &W, weight: &W) -> W {
        (self.distance)(ratio, weight)
    }

    #[inline]
    fn zero_cancel(&self, cycle: &[W]) -> W {
        (self.zero_cancel)(cycle)
    }
}

/// Run the parametric search until no cycle improves the ratio.
///
/// A negative cycle at the current ratio proposes a new ratio through
/// [`ParametricAPI::zero_cancel`]; the loop keeps the smallest proposal and
/// repeats with that ratio until no cycle improves it.  `prepare` runs before
/// every round so a caller can reset the distance map when its weight type
/// needs a clean start.
pub(crate) fn parametric_search<G, P, Prep>(
    ncf: &mut NegCycleFinder<'_, G>,
    omega: &P,
    dist: &mut HashMap<G::Node, G::Weight>,
    ratio: &mut G::Weight,
    mut prepare: Prep,
) -> Vec<G::Weight>
where
    G: Graph,
    G::Weight: Add<Output = G::Weight> + PartialOrd + Copy + Zero,
    G::Node: Copy + Eq + Hash,
    P: ParametricAPI<G::Weight>,
    Prep: FnMut(&mut HashMap<G::Node, G::Weight>),
{
    let mut best_cycle = Vec::new();
    let mut ratio_best = *ratio;

    loop {
        prepare(dist);
        let current = ratio_best;
        let get_weight = |w: &G::Weight| omega.distance(&current, w);
        for ci in ncf.howard(dist, get_weight) {
            let ri = omega.zero_cancel(&ci);
            if ri < ratio_best {
                ratio_best = ri;
                best_cycle = ci;
            }
        }
        if ratio_best >= *ratio {
            break;
        }
        *ratio = ratio_best;
    }

    best_cycle
}

/// Maximum parametric solver.
///
/// Solves the parametric network problem:
///
/// $$ \max\; r $$
///
/// subject to:
///
/// $$ d\[v\] - d\[u\] \le \text{distance}(w_{uv}, r) \qquad \forall (u,v) \in E $$
///
/// Generic over any graph type `G` implementing [`Graph`].
///
/// # Example
///
/// ```rust
/// use std::collections::HashMap;
/// use digraphx_rs::{Graph, graph_from_edges};
/// use digraphx_rs::parametric::{MaxParametricSolver, ParametricAPI};
///
/// struct MinCycle;
///
/// impl ParametricAPI<i32> for MinCycle {
///     fn distance(&self, r: &i32, w: &i32) -> i32 { *w - *r }
///     fn zero_cancel(&self, cycle: &[i32]) -> i32 {
///         cycle.iter().sum::<i32>() / cycle.len() as i32
///     }
/// }
///
/// let graph = graph_from_edges(&[
///     (0, 1, 5i32), (0, 2, 1),
///     (1, 0, 1), (1, 2, 1),
///     (2, 1, 1), (2, 0, 1),
/// ]);
/// let mut solver = MaxParametricSolver::new(&graph, MinCycle);
/// let mut dist: HashMap<i32, i32> = [(0, 0), (1, 0), (2, 0)].into();
/// let mut ratio = 100i32;
/// solver.run(&mut dist, &mut ratio);
/// assert_eq!(ratio, 1);
/// ```
pub struct MaxParametricSolver<'a, G: Graph, P> {
    ncf: NegCycleFinder<'a, G>,
    omega: P,
}

impl<'a, G, P> MaxParametricSolver<'a, G, P>
where
    G: Graph,
    G::Weight: Add<Output = G::Weight> + PartialOrd + Copy + Div<Output = G::Weight> + Zero,
    G::Node: Copy + Eq + Hash,
    P: ParametricAPI<G::Weight>,
{
    /// Create a new solver.
    pub fn new(graph: &'a G, omega: P) -> Self {
        MaxParametricSolver {
            ncf: NegCycleFinder::new(graph),
            omega,
        }
    }

    /// Run the parametric solver.
    ///
    /// $$ w_{ij}(r) = \text{distance}(w_{ij}, r) $$
    ///
    /// Updates `ratio` in place to the maximum feasible value and returns
    /// the critical cycle (the cycle that determines the optimal ratio).
    /// Returns an empty vector if no cycle was necessary.
    pub fn run(
        &mut self,
        dist: &mut HashMap<G::Node, G::Weight>,
        ratio: &mut G::Weight,
    ) -> Vec<G::Weight> {
        let reset = |d: &mut HashMap<G::Node, G::Weight>| {
            for value in d.values_mut() {
                *value = G::Weight::zero();
            }
        };
        parametric_search(&mut self.ncf, &self.omega, dist, ratio, reset)
    }
}

/// Solve a maximum parametric network problem from a callback pair.
///
/// This is the functional counterpart of
/// [`MaxParametricSolver::run`] and mirrors the C++ `max_parametric` free
/// function: it builds a [`CallbackAPI`] and delegates to the solver.
///
/// `distance(ratio, weight)` computes the effective edge distance at the
/// current parameter; `zero_cancel(cycle)` computes the ratio of a cycle.
///
/// The optimal parameter is written back through `r_opt`, and the critical
/// cycle is returned (empty when no cycle constrains the parameter).
#[allow(clippy::type_complexity)]
pub fn max_parametric<G, D, Z>(
    graph: &G,
    r_opt: &mut G::Weight,
    distance: D,
    zero_cancel: Z,
    dist: &mut HashMap<G::Node, G::Weight>,
) -> Vec<G::Weight>
where
    G: Graph,
    G::Weight: Add<Output = G::Weight> + PartialOrd + Copy + Div<Output = G::Weight> + Zero,
    G::Node: Copy + Eq + Hash,
    D: Fn(&G::Weight, &G::Weight) -> G::Weight,
    Z: Fn(&[G::Weight]) -> G::Weight,
{
    let omega = CallbackAPI::new(distance, zero_cancel);
    let mut solver = MaxParametricSolver::new(graph, omega);
    solver.run(dist, r_opt)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph_from_edges;

    struct MinCycleRatio;

    impl ParametricAPI<i32> for MinCycleRatio {
        #[inline]
        fn distance(&self, r: &i32, w: &i32) -> i32 {
            *w - *r
        }
        #[inline]
        fn zero_cancel(&self, cycle: &[i32]) -> i32 {
            cycle.iter().sum::<i32>() / cycle.len() as i32
        }
    }

    #[test]
    fn test_parametric_simple() {
        let graph = graph_from_edges(&[
            (0, 1, 5i32),
            (0, 2, 1),
            (1, 0, 1),
            (1, 2, 1),
            (2, 1, 1),
            (2, 0, 1),
        ]);
        let mut solver = MaxParametricSolver::new(&graph, MinCycleRatio);
        let mut dist: HashMap<i32, i32> = [(0, 0), (1, 0), (2, 0)].into();
        let mut ratio = 100i32;
        solver.run(&mut dist, &mut ratio);
        assert_eq!(ratio, 1);
    }

    #[test]
    fn test_parametric_negative_cycle() {
        // Edge weights: [1, 1, -3] → cycle sum = -1, zero_cancel = -1/3 = 0 (i32)
        let graph = graph_from_edges(&[(0, 1, 1i32), (1, 2, 1), (2, 0, -3)]);
        let mut solver = MaxParametricSolver::new(&graph, MinCycleRatio);
        let mut dist: HashMap<i32, i32> = [(0, 0), (1, 0), (2, 0)].into();
        let mut ratio = 100i32;
        solver.run(&mut dist, &mut ratio);
        // -1/3 truncates to 0 in integer arithmetic
        assert_eq!(ratio, 0);
    }

    #[test]
    fn test_parametric_no_cycle() {
        let graph = graph_from_edges(&[(0, 1, 1i32)]);
        let mut solver = MaxParametricSolver::new(&graph, MinCycleRatio);
        let mut dist: HashMap<i32, i32> = [(0, 0), (1, 0)].into();
        let mut ratio = 100i32;
        solver.run(&mut dist, &mut ratio);
        assert_eq!(ratio, 100);
    }
}
