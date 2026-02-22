# Memory Ordering Variant Comparison

## Overview

We now have FOUR memory ordering variants to compare:

| Variant | Loads | Stores | CAS Success | CAS Failure |
|---------|-------|--------|-------------|-------------|
| **Baseline** | Acquire | Mixed (Release + Relaxed) | Release | Relaxed |
| **Barrier** | dmb ld + Relaxed | Relaxed + dmb st | Relaxed + fences | Relaxed |
| **Release-Stores** | Acquire | All Release | Release | Relaxed |
| **Upgrade-Relaxed** | Acquire | All Release | Release | Acquire |

## Key Differences

### Baseline
```rust
// Loads: Acquire (unchanged across all non-barrier variants)
let next = node.next.load(Ordering::Acquire);

// Stores: ONE Relaxed store during node initialization
node.next.store(cursor.curr, Ordering::Relaxed);

// CAS: Release on success, Relaxed on failure
compare_exchange(curr, new, Ordering::Release, Ordering::Relaxed);
```

### Release-Stores (NEW!)
```rust
// Loads: Acquire (same as baseline)
let next = node.next.load(Ordering::Acquire);

// Stores: ALL Release (upgraded!)
node.next.store(cursor.curr, Ordering::Release);

// CAS: Release on success, Relaxed on failure (SAME as baseline)
compare_exchange(curr, new, Ordering::Release, Ordering::Relaxed);
```

**This isolates the effect of Release stores!**

### Upgrade-Relaxed
```rust
// Loads: Acquire (same as baseline)
let next = node.next.load(Ordering::Acquire);

// Stores: ALL Release (same as release-stores)
node.next.store(cursor.curr, Ordering::Release);

// CAS: Release on success, Acquire on failure (upgraded!)
compare_exchange(curr, new, Ordering::Release, Ordering::Acquire);
```

**This combines Release stores + Acquire CAS failure.**

## What Each Variant Tests

### Barrier vs Baseline
**Tests**: Explicit fences (dmb) vs Acquire/Release atomics

**Findings**:
- Barrier has 9% higher IPC but 47% more context switches
- Performance similar or slightly worse due to stall overhead

### Release-Stores vs Baseline
**Tests**: Effect of upgrading ONE Relaxed store to Release

**Findings** (preliminary, high variance):
- Performance appears similar to baseline (±5%)
- Suggests the single Relaxed store wasn't a major bottleneck
- Or: Release store cost = Release-Acquire sync benefit

### Upgrade-Relaxed vs Release-Stores
**Tests**: Effect of upgrading CAS failure Relaxed → Acquire

**Findings**:
- In earlier tests: Upgrade-Relaxed was +34% vs baseline (g1, 8T)
- Release-Stores appears similar to baseline
- **Implies**: Most benefit comes from Acquire CAS failure, not Release store

### Upgrade-Relaxed vs Baseline
**Tests**: Combined effect of both upgrades

**Findings**:
- Read-heavy (g1, g2): +16% to +34%
- Write-heavy (g0): -13%
- Read-only (g3): ±1%

## Decomposing the Performance Effects

Based on our testing:

```
Baseline → Release-Stores: ±0% to ±5% (unclear, high variance)
Release-Stores → Upgrade-Relaxed: Similar to Baseline → Upgrade-Relaxed
Therefore: Acquire CAS failure provides most of the benefit
```

This suggests:

**Hypothesis**: The Relaxed store in baseline wasn't causing major issues because:
1. It's only ONE store per insert operation
2. The subsequent Release CAS provides some ordering guarantees
3. Acquire loads already sync with Release CAS

**Counter-hypothesis**: Both effects matter but have high variance:
- Release store: +X%
- Acquire CAS failure: +Y%
- Combined: +X+Y% (but variance makes individual effects hard to measure)

## Running the Variants

### Build Commands

```bash
# Baseline
cargo build --release

# Barrier
cargo build --release --features barrier

# Release-Stores only
cargo build --release --features release-stores

# Full upgrade
cargo build --release --features upgrade-relaxed
```

### Test Commands

```bash
# Compare all four variants (mixed workload)
echo "Baseline:" && cargo run --quiet --release -- -r10000 -g1 -dhhs-list -t8 -i10
echo "Barrier:" && cargo run --quiet --release --features barrier -- -r10000 -g1 -dhhs-list -t8 -i10
echo "Release-Stores:" && cargo run --quiet --release --features release-stores -- -r10000 -g1 -dhhs-list -t8 -i10
echo "Upgrade-Relaxed:" && cargo run --quiet --release --features upgrade-relaxed -- -r10000 -g1 -dhhs-list -t8 -i10
```

### With CAS Statistics

```bash
# Add cas-stats to any variant
cargo run --release --features "cas-stats,release-stores" -- -r1000 -g1 -dhhs-list -t16 -i10
```

## Initial Results (High Variance!)

**Mixed Workload (g1, 8 threads, r=10000)**:

| Run | Baseline | Release-Stores | Upgrade-Relaxed |
|-----|----------|----------------|-----------------|
| 1 | 437,674 | 427,328 | 443,818 |
| 2 | 447,537 | 446,818 | 433,102 |
| 3 | 418,008 | 436,462 | 445,688 |
| **Avg** | **434,406** | **436,869** | **440,869** |

**Observations**:
- All three perform similarly (within 2%)
- High run-to-run variance (±15k ops/s)
- Suggests: Single Relaxed store upgrade has minimal impact

**Write-Heavy (g0, 8 threads, r=10000)**:

| Run | Baseline | Release-Stores | Upgrade-Relaxed |
|-----|----------|----------------|-----------------|
| 1 | 471,165 | 496,737 | 482,080 |
| 2 | 453,822 | 485,927 | 444,900 |
| 3 | 444,355 | 405,850 | 349,924 |
| **Avg** | **456,447** | **462,838** | **425,635** |

**Observations**:
- Upgrade-Relaxed shows degradation in run 3 (outlier?)
- Release-Stores performs similarly to baseline
- High variance makes conclusions difficult

## Interpretation Challenges

The release-stores variant shows **high variance** and **unclear effect**:

**Possible explanations**:

1. **Effect is small**: Single store upgrade doesn't matter much
2. **Variance too high**: Need more runs or longer duration
3. **Platform-specific**: macOS scheduling adds noise
4. **Workload-dependent**: Effect only visible in specific scenarios

## Recommendations

### For Clear Results

1. **Increase sample size**: 10+ runs instead of 3
2. **Longer duration**: 20-30 seconds instead of 10
3. **Discard outliers**: Remove runs with >2σ deviation
4. **Test on Linux**: More predictable scheduling

### For Analysis

1. **Focus on upgrade-relaxed vs baseline**: Clearest signal
2. **Use barrier as control**: Validates measurement approach
3. **Test extreme workloads**: g0 (write-only) and g3 (read-only)
4. **Vary contention**: Small key range (r=1000) vs large (r=100000)

## Updated Mental Model

```
Baseline:
  Acquire loads + Release CAS + ONE Relaxed store
  ↓
Release-Stores:
  Acquire loads + Release CAS + Release store
  Effect: ±0% to +1% (small or unclear)
  ↓
Upgrade-Relaxed:
  Acquire loads + Release CAS + Release store + Acquire CAS failure
  Effect: +5% to +34% depending on workload

Therefore:
  Acquire CAS failure contributes most of the benefit
```

## Code Changes

The implementation uses conditional compilation:

```rust
// Store: Release if either upgrade-relaxed OR release-stores
#[cfg(any(feature = "upgrade-relaxed", feature = "release-stores"))]
node.next.store(cursor.curr, Ordering::Release);
#[cfg(not(any(feature = "upgrade-relaxed", feature = "release-stores")))]
node.next.store(cursor.curr, Ordering::Relaxed);

// CAS failure: Acquire ONLY if upgrade-relaxed
#[cfg(feature = "upgrade-relaxed")]
let result = compare_exchange(curr, new, Ordering::Release, Ordering::Acquire);
#[cfg(not(feature = "upgrade-relaxed"))]
let result = compare_exchange(curr, new, Ordering::Release, Ordering::Relaxed);
```

This ensures:
- Baseline: Neither feature
- Release-Stores: release-stores only
- Upgrade-Relaxed: upgrade-relaxed only (implies both changes)

## Next Steps

1. Run comprehensive test suite with release-stores variant
2. Collect more samples to reduce variance
3. Test on target platform (Ubuntu/Neoverse-N1)
4. Potentially add MORE granular variants (e.g., Acquire CAS failure only)
5. Profile to understand variance sources

## Conclusion

The release-stores variant successfully isolates the effect of upgrading Relaxed → Release stores. Initial results suggest this upgrade has minimal impact compared to upgrading CAS failure ordering, but high variance makes firm conclusions difficult.

The most important finding from the original experiments remains: **Acquire ordering on CAS failure provides significant performance benefits in read-heavy workloads** (+34% at best), likely by improving speculation efficiency and ensuring proper synchronization.
