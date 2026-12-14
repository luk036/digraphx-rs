# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `min_cycle_ratio` module: `CostTimeAPI`, `MinCycleRatioSolver`, the
  `CostTimeRatio` trait, and the `min_cycle_ratio` free function (port of
  `digraphx/min_cycle_ratio.hpp`).
- `min_parametric` module: `MinParametricAPI`, `MinParametricSolver`, and the
  `min_parametric` free function with alternating predecessor/successor
  relaxation (port of `digraphx/min_parametric_q.hpp`).
- `max_parametric` free function and `CallbackAPI` adapter in `parametric`
  (port of `digraphx/parametric.hpp`).
- CSS objective wrappers `even`, `prop`, and `cprop`, plus `CssWeight::prop`
  and `CssWeight::cprop` constructors (port of `digraphx/css.hpp`).
- `fast` module (port of the `digraphx-fast` C++ project):
  - `fast::CSRGraph` and `fast::Builder` compressed sparse row storage;
  - `fast::NegCycleFinder` with `howard`, `howard_warm`, and edge-index
    callbacks / `max_cycles`;
  - `fast::max_parametric` (warm-started parametric search);
  - `fast::min_cycle_ratio`.
### Changed

### Deprecated

### Removed

### Fixed

- Relaxation passes now re-read the source node's current distance on every
  edge. The previous cached `du` made a stateful `update_ok` gate observe a
  stale value, corrupting occupancy counts and (with zero-cost self loops)
  tripping the negativity debug assertion.

### Security

## [0.1.2] - 2025-01-22

### Added
- Comprehensive code documentation with algorithm complexity
- Pre-commit hooks configuration
- Integration test suite
- Benchmark suite using criterion
- API prelude module for cleaner imports
- Graph representation standardization documentation
- Usage examples in `examples/` directory

### Changed
- Improved README with quick start guide
- Expanded crate-level documentation
- Enhanced .gitignore with common Rust patterns

### Fixed
- Removed Clippy warnings in test code

---

## [0.1.1] - 2025-01-XX

### Added
- [Your changes here]

### Changed
- [Your changes here]

### Fixed
- [Your changes here]
