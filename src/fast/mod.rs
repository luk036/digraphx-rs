//! Cache-friendly CSR graph algorithms.
//!
//! This module is the Rust port of the `digraphx-fast` C++ project. It offers
//! the same algorithms as the top-level crate, but over a compact
//! [`CSRGraph`] adjacency layout with pre-allocated per-node state and
//! warm-starting:
//!
//! - [`CSRGraph`] / [`Builder`] — compressed sparse row storage
//! - [`NegCycleFinder`] — Howard's method yielding cycle **edge indices**
//! - [`max_parametric`] — warm-started maximum parametric search
//! - [`min_cycle_ratio()`] — minimum cost-to-time ratio cycle

pub mod csr_graph;
pub mod min_cycle_ratio;
pub mod neg_cycle;
pub mod parametric;

pub use csr_graph::{Builder, CSRGraph};
pub use min_cycle_ratio::min_cycle_ratio;
pub use neg_cycle::NegCycleFinder;
pub use parametric::{edge_source, max_parametric};
