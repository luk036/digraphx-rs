//! Compressed Sparse Row (CSR) directed graph.
//!
//! Port of `digraphx-fast/include/digraphx_fast/csr_graph.hpp`. All outgoing
//! edges of a node are stored contiguously, so iteration is cache-friendly.
//! Construction uses the **Builder** pattern: `add_edge` accumulates edges in
//! an adjacency list and `build` compacts them into CSR arrays.

/// Compressed Sparse Row (CSR) directed graph.
///
/// `offsets[u] .. offsets[u + 1]` slice `targets` / `weights` to give the
/// outgoing edges of node `u`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CSRGraph<W = f64> {
    /// Number of nodes.
    pub num_nodes: usize,
    /// Number of edges.
    pub num_edges: usize,
    /// CSR offsets, length `num_nodes + 1`.
    pub offsets: Vec<u32>,
    /// CSR edge targets, length `num_edges`.
    pub targets: Vec<u32>,
    /// CSR edge weights, length `num_edges`.
    pub weights: Vec<W>,
}

impl<W> CSRGraph<W> {
    /// Return the number of nodes.
    #[inline]
    pub fn size(&self) -> usize {
        self.num_nodes
    }

    /// Start building a graph with `num_nodes` nodes.
    #[inline]
    pub fn builder(num_nodes: usize) -> Builder<W> {
        Builder::new(num_nodes)
    }

    /// Create an empty graph.
    #[inline]
    pub fn new() -> Self {
        CSRGraph {
            num_nodes: 0,
            num_edges: 0,
            offsets: Vec::new(),
            targets: Vec::new(),
            weights: Vec::new(),
        }
    }
}

/// Builder for [`CSRGraph`]: accumulates edges, then compacts to CSR.
pub struct Builder<W> {
    num_nodes: usize,
    adj: Vec<Vec<(u32, W)>>,
}

impl<W> Builder<W> {
    /// Create a builder for a graph with `num_nodes` nodes.
    #[inline]
    pub fn new(num_nodes: usize) -> Self {
        Builder {
            num_nodes,
            adj: (0..num_nodes).map(|_| Vec::new()).collect(),
        }
    }

    /// Add edge `u -> v` with weight `w`.
    ///
    /// # Panics
    ///
    /// Panics if `u` or `v` is out of range.
    #[inline]
    pub fn add_edge(&mut self, u: u32, v: u32, w: W) {
        assert!(
            (u as usize) < self.num_nodes && (v as usize) < self.num_nodes,
            "edge endpoint out of range"
        );
        self.adj[u as usize].push((v, w));
    }

    /// Finalize the CSR representation.
    pub fn build(self) -> CSRGraph<W> {
        let mut g = CSRGraph {
            num_nodes: self.num_nodes,
            num_edges: 0,
            offsets: vec![0u32; self.num_nodes + 1],
            targets: Vec::new(),
            weights: Vec::new(),
        };

        for i in 0..self.num_nodes {
            g.offsets[i + 1] = self.adj[i].len() as u32;
        }
        for i in 1..=self.num_nodes {
            g.offsets[i] += g.offsets[i - 1];
        }

        g.num_edges = g.offsets[self.num_nodes] as usize;
        g.targets = vec![0u32; g.num_edges];
        g.weights = Vec::with_capacity(g.num_edges);

        let mut pos: Vec<u32> = g.offsets.clone();
        for (u, edges) in self.adj.into_iter().enumerate() {
            for (v, w) in edges {
                let p = pos[u] as usize;
                pos[u] += 1;
                g.targets[p] = v;
                g.weights.push(w);
            }
        }

        // Keep weights at exactly num_edges entries (push order matches p).
        debug_assert_eq!(g.weights.len(), g.num_edges);
        g
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_csr() {
        let mut builder = CSRGraph::<f64>::builder(3);
        builder.add_edge(0, 1, 1.0);
        builder.add_edge(1, 2, 2.0);
        builder.add_edge(2, 0, 3.0);
        let g = builder.build();

        assert_eq!(g.num_nodes, 3);
        assert_eq!(g.num_edges, 3);
        assert_eq!(g.offsets, vec![0, 1, 2, 3]);
        assert_eq!(g.targets, vec![1, 2, 0]);
        assert_eq!(g.weights, vec![1.0, 2.0, 3.0]);
    }

    #[test]
    fn test_multi_edge_per_node() {
        let mut builder = CSRGraph::<i32>::builder(2);
        builder.add_edge(0, 1, 5);
        builder.add_edge(0, 0, -1);
        builder.add_edge(1, 0, 2);
        let g = builder.build();

        assert_eq!(g.offsets, vec![0, 2, 3]);
        assert_eq!(&g.targets[0..2], &[1, 0]);
        assert_eq!(&g.weights[0..2], &[5, -1]);
        assert_eq!(g.size(), 2);
    }

    #[test]
    fn test_empty() {
        let g = CSRGraph::<f64>::builder(0).build();
        assert_eq!(g.num_nodes, 0);
        assert_eq!(g.num_edges, 0);
        assert_eq!(g.offsets, vec![0]);
    }
}
