# Lock-Free Linked List Benchmark

Compares throughput of read-only operations (`contains()`) with different memory orderings.

## Description

This benchmark compares:
1. **Relaxed implementation** - Same as Coq-verified code
2. **Non-relaxed implementation** - Manual barriers using inline assembly (OCaml memory model)

Tests lock-free linked list (`src/list.rs`) with varying thread counts and memory ordering strategies.

## Quick Start

```sh
# Build and run
./test.sh

# Stress test
./stress_test.sh
```

## Requirements

- **OS**: Ubuntu (tested on 22.04.5 LTS)
- **Architecture**: ARMv8 (Aarch64)
  - Uses inline assembly to mimic OCaml compiler behavior
  - See `src/pointers.rs` for assembly usage
- **Rust**: Latest stable compiler
- **CPU**: Tested on Neoverse-N1 (80 cores)

## Repository Structure

```
lock-free-list/
├── README.md              # This file
├── Cargo.toml             # Rust project config
├── test.sh                # Main benchmark script
├── stress_test.sh         # Stress testing
│
├── src/                   # Rust source code
│   ├── list.rs            # Lock-free linked list
│   └── pointers.rs        # Inline assembly barriers
│
├── docs/                  # Analysis documentation
│   ├── BENCHMARK_ANALYSIS.md
│   ├── CAS_ANALYSIS.md
│   ├── SCALING_ANALYSIS.md
│   ├── PERFORMANCE_FACTORS.md
│   └── ... (more analysis)
│
├── results/               # Benchmark results
│   ├── benchmark_results.csv
│   ├── thread_scaling_results.csv
│   └── performance_counters.csv
│
└── target/                # Rust build artifacts (generated)
```

## Results

See `results/` directory for CSV data and `docs/` for detailed analysis.

## Related Work

This benchmark is part of the load-buffering variance research project.
See main benchmarks repo README for context on memory ordering performance variance.
