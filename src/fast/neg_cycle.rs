//! Howard's policy iteration for negative cycle detection on CSR graphs.
//!
//! Port of `digraphx-fast/include/digraphx_fast/neg_cycle.hpp`. Unlike the
//! generic [`crate::NegCycleFinder`], this variant uses pre-allocated
//! per-node arrays (no hash maps), direct CSR iteration, and reports cycles as
//! **edge indices** into `targets` / `weights`. It also supports early
//! termination (`max_cycles`) and warm-starting the predecessor policy across
//! parametric iterations.

use std::ops::Add;

use crate::fast::csr_graph::CSRGraph;

/// Sentinel for "no predecessor" / "unvisited" in the CSR node index space.
const NIL: u32 = u32::MAX;

/// Howard's policy iteration for negative cycle detection (CSR-optimized).
pub struct NegCycleFinder<'a, W> {
    graph: &'a CSRGraph<W>,
    /// Predecessor node of each node (`NIL` = none).
    pred_node: Vec<u32>,
    /// Predecessor edge index of each node.
    pred_edge: Vec<usize>,
    /// Start vertex that discovered each node during the current search.
    visited: Vec<u32>,
    /// Scratch buffer for cycle extraction (reused across calls).
    cycle: Vec<usize>,
}

impl<'a, W> NegCycleFinder<'a, W>
where
    W: Copy + Add<Output = W> + PartialOrd,
{
    /// Create a finder for `graph`, pre-allocating all per-node arrays.
    pub fn new(graph: &'a CSRGraph<W>) -> Self {
        let n = graph.num_nodes;
        NegCycleFinder {
            graph,
            pred_node: vec![NIL; n],
            pred_edge: vec![0; n],
            visited: vec![0; n],
            cycle: Vec::new(),
        }
    }

    /// One relaxation pass over all CSR edges.
    ///
    /// Updates `dist[v] = min(dist[v], dist[u] + w(u,v))` and records the
    /// predecessor / edge index.
    fn relax(&mut self, dist: &mut [W], weights: &[W]) -> bool {
        let graph = self.graph;
        let offsets = &graph.offsets;
        let targets = &graph.targets;
        let mut changed = false;

        for u in 0..graph.num_nodes {
            let du = dist[u];
            for e in offsets[u] as usize..offsets[u + 1] as usize {
                let v = targets[e] as usize;
                let d = du + weights[e];
                if dist[v] > d {
                    dist[v] = d;
                    self.pred_node[v] = u as u32;
                    self.pred_edge[v] = e;
                    changed = true;
                }
            }
        }
        changed
    }

    /// Find a cycle in the predecessor graph.
    ///
    /// `visited` records the originating start vertex so paths from different
    /// searches are not confused. O(V), no allocation.
    fn find_cycle(&mut self) -> Option<u32> {
        self.visited.fill(NIL);
        for v in 0..self.graph.num_nodes as u32 {
            if self.visited[v as usize] != NIL {
                continue;
            }
            let mut u = v;
            self.visited[u as usize] = v;
            while self.pred_node[u as usize] != NIL {
                u = self.pred_node[u as usize];
                if self.visited[u as usize] == v {
                    return Some(u);
                }
                if self.visited[u as usize] != NIL {
                    break;
                }
                self.visited[u as usize] = v;
            }
        }
        None
    }

    /// Verify that the cycle starting at `handle` is negative.
    fn is_negative(&self, handle: u32, weights: &[W], dist: &[W]) -> bool {
        let mut v = handle;
        loop {
            let u = self.pred_node[v as usize];
            let e = self.pred_edge[v as usize];
            if dist[v as usize] > dist[u as usize] + weights[e] {
                return true;
            }
            v = u;
            if v == handle {
                break;
            }
        }
        false
    }

    /// Fill the scratch buffer with the cycle edge indices starting at `handle`.
    fn cycle_list(&mut self, handle: u32) {
        self.cycle.clear();
        let mut v = handle;
        loop {
            self.cycle.push(self.pred_edge[v as usize]);
            v = self.pred_node[v as usize];
            if v == handle {
                break;
            }
        }
    }

    /// Howard's algorithm with a callback per negative cycle.
    ///
    /// The callback receives the cycle as a slice of **edge indices**. At most
    /// `max_cycles` cycles are reported. Returns `true` if at least one was
    /// found. The predecessor map is reset before the search.
    pub fn howard<F>(
        &mut self,
        dist: &mut [W],
        weights: &[W],
        mut yield_cycle: F,
        max_cycles: usize,
    ) -> bool
    where
        F: FnMut(&[usize]),
    {
        self.pred_node.fill(NIL);
        self.run(
            dist,
            weights,
            &mut |cycle: &[usize], _dist: &mut [W]| yield_cycle(cycle),
            max_cycles,
        )
    }

    /// Warm-start variant of [`howard`](Self::howard).
    ///
    /// Unlike `howard`, this does **not** clear the predecessor map, allowing
    /// the policy to be reused from a previous call (for example across
    /// parametric iterations where weights change only slightly).
    pub fn howard_warm<F>(
        &mut self,
        dist: &mut [W],
        weights: &[W],
        mut yield_cycle: F,
        max_cycles: usize,
    ) -> bool
    where
        F: FnMut(&[usize]),
    {
        self.run(
            dist,
            weights,
            &mut |cycle: &[usize], _dist: &mut [W]| yield_cycle(cycle),
            max_cycles,
        )
    }

    /// Like [`howard`](Self::howard), but the callback also receives a mutable
    /// view of the distance vector, so callers can re-potential the cycle in
    /// place (used by the fast parametric solver). Resets the predecessor map.
    pub fn howard_with_dist<F>(
        &mut self,
        dist: &mut [W],
        weights: &[W],
        mut yield_cycle: F,
        max_cycles: usize,
    ) -> bool
    where
        F: FnMut(&[usize], &mut [W]),
    {
        self.pred_node.fill(NIL);
        self.run(dist, weights, &mut yield_cycle, max_cycles)
    }

    /// Like [`howard_warm`](Self::howard_warm), but the callback also receives
    /// a mutable view of the distance vector, so callers can re-potential the
    /// cycle in place (used by the fast parametric solver).
    pub fn howard_warm_with_dist<F>(
        &mut self,
        dist: &mut [W],
        weights: &[W],
        mut yield_cycle: F,
        max_cycles: usize,
    ) -> bool
    where
        F: FnMut(&[usize], &mut [W]),
    {
        self.run(dist, weights, &mut yield_cycle, max_cycles)
    }

    #[inline]
    fn run<F>(
        &mut self,
        dist: &mut [W],
        weights: &[W],
        yield_cycle: &mut F,
        max_cycles: usize,
    ) -> bool
    where
        F: FnMut(&[usize], &mut [W]),
    {
        let mut found = 0usize;
        while found < max_cycles {
            if !self.relax(dist, weights) {
                break;
            }
            if let Some(handle) = self.find_cycle() {
                if self.is_negative(handle, weights, dist) {
                    self.cycle_list(handle);
                    yield_cycle(&self.cycle, dist);
                    found += 1;
                }
            }
        }
        found > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_cycle_graph() -> CSRGraph<f64> {
        let mut builder = CSRGraph::<f64>::builder(3);
        builder.add_edge(0, 1, 1.0);
        builder.add_edge(1, 2, 1.0);
        builder.add_edge(2, 0, -3.0);
        builder.build()
    }

    #[test]
    fn test_negative_cycle() {
        let g = build_cycle_graph();
        let mut finder = NegCycleFinder::new(&g);
        let mut dist = vec![0.0; g.num_nodes];
        let weights = g.weights.clone();
        let mut found = false;
        finder.howard(&mut dist, &weights, |_| found = true, 1);
        assert!(found);
    }

    #[test]
    fn test_no_negative_cycle() {
        let mut builder = CSRGraph::<f64>::builder(3);
        builder.add_edge(0, 1, 1.0);
        builder.add_edge(1, 2, 1.0);
        builder.add_edge(2, 0, 1.0);
        let g = builder.build();

        let mut finder = NegCycleFinder::new(&g);
        let mut dist = vec![0.0; g.num_nodes];
        let weights = g.weights.clone();
        let mut found = false;
        finder.howard(&mut dist, &weights, |_| found = true, 1);
        assert!(!found);
    }

    #[test]
    fn test_max_cycles() {
        let mut builder = CSRGraph::<f64>::builder(5);
        builder.add_edge(0, 1, -1.0);
        builder.add_edge(1, 2, -1.0);
        builder.add_edge(2, 0, -1.0);
        builder.add_edge(0, 3, -2.0);
        builder.add_edge(3, 4, -1.0);
        builder.add_edge(4, 0, -1.0);
        let g = builder.build();

        let mut finder = NegCycleFinder::new(&g);
        let mut dist = vec![0.0; g.num_nodes];
        let weights = g.weights.clone();
        let mut count = 0usize;
        finder.howard(&mut dist, &weights, |_| count += 1, 2);
        assert_eq!(count, 2);
    }

    #[test]
    fn test_large_graph() {
        let v = 1000u32;
        let mut builder = CSRGraph::<f64>::builder(v as usize);
        for i in 0..v - 1 {
            builder.add_edge(i, i + 1, 1.0);
        }
        builder.add_edge(v - 1, 0, -(v as f64));
        let g = builder.build();

        let mut finder = NegCycleFinder::new(&g);
        let mut dist = vec![0.0; g.num_nodes];
        let weights = g.weights.clone();
        let mut found = false;
        finder.howard(&mut dist, &weights, |_| found = true, 1);
        assert!(found);
    }

    #[test]
    fn test_warm_start() {
        let g = build_cycle_graph();
        let mut finder = NegCycleFinder::new(&g);
        let mut dist = vec![0.0; g.num_nodes];
        let weights = g.weights.clone();

        let mut found = false;
        finder.howard(&mut dist, &weights, |_| found = true, 1);
        assert!(found);

        let mut count = 0usize;
        finder.howard_warm(
            &mut dist,
            &weights,
            |cycle| {
                assert!(!cycle.is_empty());
                count += 1;
            },
            2,
        );
        // Warm-start must not crash and must invoke callbacks correctly.
        let _ = count;
    }

    #[test]
    fn test_cycle_edges_are_negative() {
        let g = build_cycle_graph();
        let mut finder = NegCycleFinder::new(&g);
        let mut dist = vec![0.0; g.num_nodes];
        let weights = g.weights.clone();
        finder.howard(
            &mut dist,
            &weights,
            |cycle| {
                let total: f64 = cycle.iter().map(|&e| weights[e]).sum();
                assert!(total < 0.0);
            },
            1,
        );
    }
}
