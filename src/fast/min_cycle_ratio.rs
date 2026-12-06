//! Minimum cost-to-time ratio cycle on CSR graphs.
//!
//! Port of `digraphx-fast/include/digraphx_fast/min_cycle_ratio.hpp`. Solves
//! the same minimum-cycle-ratio problem as [`crate::min_cycle_ratio()`], but on
//! a cache-friendly [`CSRGraph`] using the warm-started fast parametric solver.

use crate::fast::csr_graph::CSRGraph;
use crate::fast::parametric::max_parametric;
use crate::min_cycle_ratio::CostTimeRatio;

/// Find the minimum cost-to-time ratio cycle on a CSR graph.
///
/// `get_cost(e)` / `get_time(e)` map a CSR edge index to its cost and time
/// columns. `r0` is updated in place to the minimum ratio; the critical cycle
/// is returned as a list of edge indices.
pub fn min_cycle_ratio<W, FC, FT>(
    graph: &CSRGraph<W>,
    r0: &mut W,
    get_cost: FC,
    get_time: FT,
    dist: &mut [W],
    max_iters: usize,
) -> Vec<usize>
where
    W: CostTimeRatio,
    FC: Fn(usize) -> W,
    FT: Fn(usize) -> W,
{
    let calc_weight = |r: &W, e: usize| get_cost(e) - *r * get_time(e);

    let calc_ratio = |cycle: &[usize], _graph: &CSRGraph<W>| {
        let mut total_cost = W::zero();
        let mut total_time = W::zero();
        for &e in cycle {
            total_cost = total_cost + get_cost(e);
            total_time = total_time + get_time(e);
        }
        if total_time == W::zero() {
            W::unbounded_ratio()
        } else {
            total_cost / total_time
        }
    };

    max_parametric(graph, r0, calc_weight, calc_ratio, dist, max_iters)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_min_cycle_ratio_csr() {
        // 0 -> 1 cost 5; 1 -> 0 cost 1; both unit time => ratio 3.
        let mut builder = CSRGraph::<f64>::builder(2);
        builder.add_edge(0, 1, 5.0);
        builder.add_edge(1, 0, 1.0);
        let g = builder.build();

        let mut dist = vec![0.0; g.num_nodes];
        let mut r = 100.0;
        let cycle = min_cycle_ratio(&g, &mut r, |e| g.weights[e], |_| 1.0, &mut dist, 1000);
        assert!(!cycle.is_empty());
        assert!((r - 3.0).abs() < 1e-9, "r = {r}");
    }

    #[test]
    fn test_min_cost_to_time_ratio_csr() {
        // 0 -> 1 cost 5 time 2; 1 -> 0 cost 1 time 2 => ratio 1.5.
        let mut builder = CSRGraph::<f64>::builder(2);
        builder.add_edge(0, 1, 5.0);
        builder.add_edge(1, 0, 1.0);
        let g = builder.build();

        let mut dist = vec![0.0; g.num_nodes];
        let mut r = 100.0;
        let cycle = min_cycle_ratio(&g, &mut r, |e| g.weights[e], |_| 2.0, &mut dist, 1000);
        assert!(!cycle.is_empty());
        assert!((r - 1.5).abs() < 1e-9, "r = {r}");
    }
}
