//! Maximum parametric network problem on CSR graphs.
//!
//! Port of `digraphx-fast/include/digraphx_fast/parametric.hpp`. Uses Howard's
//! algorithm with warm-start: distances and predecessor information persist
//! across parametric iterations for faster convergence.

use std::ops::Add;
use std::ops::Sub;

use crate::fast::csr_graph::CSRGraph;
use crate::fast::neg_cycle::NegCycleFinder;
use crate::Zero;

/// Return the source node of CSR edge `e`.
///
/// Uses the (non-decreasing) `offsets` array as a partition: finds the unique
/// `u` with `offsets[u] <= e < offsets[u + 1]`.
#[inline]
pub fn edge_source<W>(graph: &CSRGraph<W>, e: usize) -> u32 {
    let e = e as u32;
    // Find the first `u` with `offsets[u + 1] > e`.
    let mut lo = 0usize;
    let mut hi = graph.num_nodes;
    while lo < hi {
        let mid = (lo + hi) / 2;
        if graph.offsets[mid + 1] <= e {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo as u32
}

/// Solve a maximum parametric network problem on a CSR graph.
///
/// Maximize `r` such that
///
/// $$ d\[v\] - d\[u\] \le w_r(e) \quad \forall e(u,v) \in E. $$
///
/// `distance(r, e)` computes the weight of edge `e` at parameter `r`;
/// `zero_cancel(cycle, graph)` computes the ratio of a cycle given as edge
/// indices. `r_opt` is updated in place; the critical cycle is returned.
pub fn max_parametric<W, Dist, Ratio>(
    graph: &CSRGraph<W>,
    r_opt: &mut W,
    distance: Dist,
    zero_cancel: Ratio,
    dist: &mut [W],
    max_iters: usize,
) -> Vec<usize>
where
    W: Copy + Add<Output = W> + Sub<Output = W> + PartialOrd + Zero,
    Dist: Fn(&W, usize) -> W,
    Ratio: Fn(&[usize], &CSRGraph<W>) -> W,
{
    let mut ncf = NegCycleFinder::new(graph);
    let mut c_opt: Vec<usize> = Vec::new();
    let mut weights = vec![W::zero(); graph.num_edges];

    for niter in 0..max_iters {
        for (e, weight) in weights.iter_mut().enumerate() {
            *weight = distance(r_opt, e);
        }

        let mut update = |cycle: &[usize], dist: &mut [W]| {
            let r_min = zero_cancel(cycle, graph);
            if r_min < *r_opt {
                c_opt = cycle.to_vec();
                *r_opt = r_min;
                // Re-potential the cycle so the next iteration starts warm.
                for &e in cycle {
                    let u = edge_source(graph, e) as usize;
                    let v = graph.targets[e] as usize;
                    dist[u] = dist[v] - weights[e];
                }
            }
        };

        let found = if niter == 0 {
            ncf.howard_with_dist(dist, &weights, &mut update, 1)
        } else {
            ncf.howard_warm_with_dist(dist, &weights, &mut update, 1)
        };

        if !found {
            break;
        }
    }

    c_opt
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cycle_ratio(cycle: &[usize], graph: &CSRGraph<f64>) -> f64 {
        let total: f64 = cycle.iter().map(|&e| graph.weights[e]).sum();
        total / cycle.len() as f64
    }

    #[test]
    fn test_edge_source() {
        let mut builder = CSRGraph::<f64>::builder(3);
        builder.add_edge(0, 1, 1.0);
        builder.add_edge(0, 2, 2.0);
        builder.add_edge(1, 2, 3.0);
        builder.add_edge(2, 0, 4.0);
        let g = builder.build();

        assert_eq!(edge_source(&g, 0), 0);
        assert_eq!(edge_source(&g, 1), 0);
        assert_eq!(edge_source(&g, 2), 1);
        assert_eq!(edge_source(&g, 3), 2);
    }

    #[test]
    fn test_max_parametric_simple() {
        // Min mean cycle is 1.
        let mut builder = CSRGraph::<f64>::builder(3);
        builder.add_edge(0, 1, 5.0);
        builder.add_edge(0, 2, 1.0);
        builder.add_edge(1, 0, 1.0);
        builder.add_edge(1, 2, 1.0);
        builder.add_edge(2, 1, 1.0);
        builder.add_edge(2, 0, 1.0);
        let g = builder.build();

        let mut dist = vec![0.0; g.num_nodes];
        let mut r = 100.0;
        let cycle = max_parametric(
            &g,
            &mut r,
            |r: &f64, e: usize| g.weights[e] - *r,
            cycle_ratio,
            &mut dist,
            1000,
        );
        assert!(!cycle.is_empty());
        assert!((r - 1.0).abs() < 1e-9, "r = {r}");
    }
}
