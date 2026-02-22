# CP Benchmark Testing Guide

## Quick Start

### Prerequisites
- Rust toolchain (tested with 1.91.0+)
- 8+ CPU cores recommended
- macOS or Linux (ARM64 recommended, x86 also works)

### Basic Tests

```bash
# Navigate to benchmark directory
cd cp/

# Run default test (all three variants)
./test.sh

# Or run individual variants manually:
cargo run --release -- -r1000 -g3 -dhhs-list -t8 -i10
cargo run --release --features barrier -- -r1000 -g3 -dhhs-list -t8 -i10
cargo run --release --features upgrade-relaxed -- -r1000 -g3 -dhhs-list -t8 -i10
```

## Understanding the Parameters

### Command Line Arguments

```bash
cargo run --release [--features <FEATURES>] -- <ARGS>
```

**Features** (optional, can combine with commas):
- `barrier` - Use relaxed atomics + explicit ARM dmb fences (OCaml-style)
- `upgrade-relaxed` - Upgrade all Relaxed orderings to Acquire/Release
- `sc` - Use sequential consistency (strongest ordering)
- `cas-stats` - Track and report CAS success/failure rates

**Arguments**:
- `-r <RANGE>` - Key range [0..RANGE] (default: 100000)
  - Smaller = more contention (try 1000 for high contention)
  - Larger = less contention (try 100000 for realistic workload)

- `-g <GET_RATE>` - Read operation percentage:
  - `0` = Write-only (0% read, 100% write)
  - `1` = Balanced (50% read, 50% write)
  - `2` = Read-intensive (90% read, 10% write)
  - `3` = Read-only (100% read, 0% write)

- `-d <DATA_STRUCTURE>` - Data structure to test:
  - `hhs-list` - Harris-Herlihy-Shavit (fastest, no cleanup)
  - `hlist` - Harris (cleans up chains of marked nodes)
  - `hmlist` - Harris-Michael (cleans up single nodes)
  - `hash-map` - Lock-free hash map
  - `nm-tree` - NMTree

- `-t <THREADS>` - Number of threads (default: 1)
  - Use `$(nproc)` on Linux or `$(sysctl -n hw.ncpu)` on macOS

- `-i <INTERVAL>` - Duration in seconds (default: 10)

### Examples

```bash
# High contention, mixed workload
cargo run --release -- -r1000 -g1 -dhhs-list -t8 -i10

# Low contention, read-heavy
cargo run --release -- -r100000 -g2 -dhhs-list -t4 -i10

# Extreme contention for stress testing
cargo run --release -- -r100 -g1 -dhhs-list -t16 -i5
```

## Recommended Test Suites

### 1. Basic Comparison (Quick, ~2 minutes)

```bash
# Test all three variants on mixed workload
for variant in "" "barrier" "upgrade-relaxed"; do
  echo "Testing: ${variant:-baseline}"
  cargo run --quiet --release ${variant:+--features $variant} -- \
    -r10000 -g1 -dhhs-list -t8 -i10 | grep "ops/s:"
done
```

### 2. Workload Sweep (Medium, ~5 minutes)

```bash
# Test across all workload types
for g in 0 1 2 3; do
  echo "=== Workload g$g ==="
  echo "Baseline:"
  cargo run --quiet --release -- -r10000 -g$g -dhhs-list -t8 -i10 | grep "ops/s:"
  echo "Upgrade-Relaxed:"
  cargo run --quiet --release --features upgrade-relaxed -- \
    -r10000 -g$g -dhhs-list -t8 -i10 | grep "ops/s:"
done
```

### 3. Thread Scaling (Long, ~15 minutes)

```bash
# Test scaling from 1 to 16 threads
for threads in 1 2 4 8 16; do
  echo "=== $threads threads ==="
  for variant in "" "upgrade-relaxed"; do
    echo "${variant:-baseline}:"
    cargo run --quiet --release ${variant:+--features $variant} -- \
      -r10000 -g1 -dhhs-list -t$threads -i10 | grep "ops/s:"
  done
done
```

### 4. CAS Failure Analysis (Medium, ~5 minutes)

```bash
# Compare CAS success rates
echo "=== CAS Statistics at High Contention ==="
for variant in "" "barrier" "upgrade-relaxed"; do
  echo "Testing: ${variant:-baseline}"
  cargo run --quiet --release --features "cas-stats${variant:+,$variant}" -- \
    -r1000 -g1 -dhhs-list -t16 -i10 | grep -E "ops/s:|CAS|Total:"
  echo ""
done
```

### 5. Performance Counter Collection (macOS)

```bash
# Collect detailed performance metrics
echo "=== Performance Counters ==="
for variant in "" "barrier" "upgrade-relaxed"; do
  echo "Testing: ${variant:-baseline}"
  /usr/bin/time -l cargo run --quiet --release ${variant:+--features $variant} -- \
    -r10000 -g1 -dhhs-list -t8 -i10 2>&1 | \
    grep -E "ops/s:|instructions|cycles|context switches"
  echo ""
done
```

## Interpreting Results

### Performance Metrics

**ops/s (operations per second)**:
- Primary metric - higher is better
- Varies by 10-40% between variants
- Watch for warmup effects (first run may be slower)

**CAS Statistics** (with `cas-stats` feature):
- Insert/Remove CAS: Should be 99%+ success rate
- Cleanup CAS: 30-40% success is normal (optional operation)
- If overall < 95%, increase key range to reduce contention

**Performance Counters** (macOS `time -l`):
- **IPC** (instructions/cycles): Higher = better CPU utilization
- **Instructions retired**: Fewer = less wasted work
- **Context switches**: More = more OS scheduler interference

### Expected Results

Based on our testing on Apple Silicon (8 cores):

| Workload | Baseline | Upgrade-Relaxed | Speedup |
|----------|----------|-----------------|---------|
| Read-only (g3) | 11.3M ops/s | 11.4M ops/s | ±0% |
| Read-intensive (g2) | 320k ops/s | 374k ops/s | **+16%** |
| Mixed (g1, 8T) | 335k ops/s | 449k ops/s | **+34%** |
| Write-heavy (g0) | 507k ops/s | 440k ops/s | **-13%** |

**Platform differences**:
- Results will differ on Intel x86 (stronger TSO memory model)
- Server ARM (Neoverse-N1) may show larger effects
- Your mileage may vary!

### Common Issues

**High variance between runs**:
- First run often slower (JIT warmup, cold caches)
- Solution: Run 3-5 times, discard first result
- Or use longer duration (`-i20` or `-i30`)

**Unexpectedly low throughput**:
- Check CPU frequency (thermal throttling?)
- Verify no other heavy processes running
- Try different key ranges to find sweet spot

**Build errors**:
- Ensure Rust 1.91.0+ (earlier versions may not support features)
- On macOS: `rustup update stable`
- On Linux: Use rustup or distribution package manager

## Advanced Testing

### Combining Features

```bash
# Test with multiple features
cargo run --release --features "cas-stats,upgrade-relaxed" -- \
  -r10000 -g1 -dhhs-list -t8 -i10
```

### Different Data Structures

```bash
# Compare list implementations
for ds in hlist hmlist hhs-list; do
  echo "Testing $ds:"
  cargo run --quiet --release -- -r10000 -g1 -d$ds -t8 -i10 | grep "ops/s:"
done
```

### Stress Testing

```bash
# Maximum contention (very small key range)
cargo run --release -- -r10 -g1 -dhhs-list -t16 -i10

# Should see lots of CAS failures with cas-stats
cargo run --release --features cas-stats -- -r10 -g1 -dhhs-list -t16 -i10
```

### Profiling (Linux with perf)

```bash
# Collect performance events (requires perf)
perf stat -e cycles,instructions,cache-misses,cache-references \
  cargo run --release -- -r10000 -g1 -dhhs-list -t8 -i10

# Profile with flamegraph
cargo install flamegraph
cargo flamegraph --release -- -r10000 -g1 -dhhs-list -t8 -i10
```

## Automation Scripts

### Run All Tests (Comprehensive)

```bash
#!/bin/bash
# Save as run_all_tests.sh

echo "Building all variants..."
cargo build --release
cargo build --release --features barrier
cargo build --release --features upgrade-relaxed

echo "=== Workload Comparison ==="
for g in 0 1 2 3; do
  ./test_workload.sh $g
done

echo "=== Thread Scaling ==="
./test_scaling.sh

echo "=== CAS Analysis ==="
./test_cas_stats.sh

echo "Done! Check results in *.csv files"
```

### Parse and Export Results

```bash
# Extract ops/s to CSV
echo "variant,workload,threads,ops_per_sec" > results.csv

for variant in baseline barrier upgrade-relaxed; do
  for g in 0 1 2 3; do
    for t in 1 2 4 8; do
      ops=$(cargo run --quiet --release \
        ${variant:+--features $variant} -- \
        -r10000 -g$g -dhhs-list -t$t -i10 | \
        grep "ops/s:" | awk '{print $2}')
      echo "$variant,g$g,$t,$ops" >> results.csv
    done
  done
done
```

## Reproducing Published Results

### Exact Commands Used

```bash
# Thread scaling results
cargo run --quiet --release -- -r10000 -g1 -dhhs-list -t8 -i10
cargo run --quiet --release --features barrier -- -r10000 -g1 -dhhs-list -t8 -i10
cargo run --quiet --release --features upgrade-relaxed -- -r10000 -g1 -dhhs-list -t8 -i10

# Workload comparison
cargo run --quiet --release -- -r10000 -g0 -dhhs-list -t8 -i10  # Write-heavy
cargo run --quiet --release --features upgrade-relaxed -- -r10000 -g0 -dhhs-list -t8 -i10

# CAS stats (high contention)
cargo run --release --features cas-stats -- -r1000 -g1 -dhhs-list -t16 -i10
cargo run --release --features "cas-stats,upgrade-relaxed" -- -r1000 -g1 -dhhs-list -t16 -i10

# Performance counters (macOS)
/usr/bin/time -l cargo run --quiet --release -- -r10000 -g1 -dhhs-list -t8 -i10
```

## Troubleshooting

### "error: feature may not be used on stable release channel"
- Remove `#![feature(...)]` from src/main.rs if present
- We removed this during testing; shouldn't occur on latest code

### Benchmark runs too slowly
- Reduce `-i` interval (e.g., `-i5` instead of `-i10`)
- Reduce thread count if fewer cores available
- Check system load (`top` or Activity Monitor)

### Results don't match published numbers
- Different CPU architecture (expected)
- Different OS (expected)
- Check Rust version: `rustc --version`
- Verify release mode: `--release` flag present
- Try multiple runs to account for variance

## Next Steps

After running basic tests:

1. **Analyze CSV data**: Import `benchmark_results_comprehensive.csv` into Excel/Python
2. **Read analysis documents**: See `FINAL_SUMMARY.md`, `SCALING_ANALYSIS.md`, `CAS_ANALYSIS.md`
3. **Run on different platforms**: Ubuntu/Neoverse-N1 for original target environment
4. **Explore parameter space**: Different key ranges, workloads, thread counts
5. **Profile hotspots**: Use perf/Instruments to understand where time is spent

## References

- `README.md` - Original benchmark description
- `FINAL_SUMMARY.md` - Executive summary of all results
- `SCALING_ANALYSIS.md` - Thread scaling deep dive
- `CAS_ANALYSIS.md` - CAS failure rate investigation
- `RESULTS_ANALYSIS.md` - Workload comparison details
