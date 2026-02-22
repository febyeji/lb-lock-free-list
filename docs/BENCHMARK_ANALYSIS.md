# CP Benchmark Analysis

## Summary

The cp benchmark compares three memory ordering strategies for lock-free linked lists:

1. **Baseline**: Mixed Acquire/Release + Relaxed orderings
2. **Barrier**: Relaxed atomics + explicit ARM `dmb` fences (OCaml-style)
3. **Upgrade-Relaxed**: All atomics use Acquire/Release (new variant)

## Initial Results (macOS, Apple Silicon, 8 cores)

Parameters: `-r1000 -g3 -dhhs-list -t8 -i10`
- Key range: 1000
- Workload: 100% read-only (no writes)
- Threads: 8
- Duration: 10 seconds

| Variant | Average ops/s | Std Dev | Relative |
|---------|--------------|---------|----------|
| Baseline | 11,316,342 | 437,849 | 100.00% |
| Barrier | 11,291,533 | 420,098 | 99.78% |
| Upgrade-Relaxed | 11,355,426 | 243,887 | 100.35% |

**Finding**: Performance differences < 1%, within variance.

## Why the benchmark is not sensitive enough

### 1. Read-only workload
- `-g3` = 100% get operations, 0% insert/remove
- No write contention → minimal synchronization stress
- Memory ordering differences most visible during concurrent writes

### 2. Small key range
- Only 1000 keys with 500 prefilled
- High cache locality (data stays in L1/L2)
- Hides memory ordering overhead

### 3. High variance
- Run-to-run variance (4% of mean) exceeds difference between variants (< 1%)
- Need larger sample size or longer runs

### 4. Platform considerations
- README specifies Ubuntu/Neoverse-N1 (server ARM64)
- Apple Silicon has aggressive out-of-order execution
- May hide weak memory ordering effects

## Recommendations for better sensitivity

### Increase write contention
```bash
# 50% read, 50% write (g1)
cargo run --release -- -r10000 -g1 -dhhs-list -t8 -i20

# 100% write (g0)
cargo run --release -- -r10000 -g0 -dhhs-list -t8 -i20
```

### Increase key range
- Use `-r10000` or `-r100000` to reduce cache effects
- Forces more memory bus traffic

### Test different algorithms
- HList (harris): Cleans up chains of marked nodes
- HMList (harris-michael): Cleans up single nodes
- HHSList (harris-herlihy-shavit): No cleanup (fastest, but most sensitive)

### Run on target platform
- Original benchmark designed for Ubuntu/Neoverse-N1
- Server-class ARM processors may show larger differences
- x86 has stronger TSO memory model (less difference expected)

## Memory Ordering Changes

### Baseline → Barrier
- Acquire loads → `dmb ld` + Relaxed load
- Release stores → Relaxed store + `dmb st`
- AcqRel RMW → `dmb ld` + Relaxed RMW + `dmb st`

### Baseline → Upgrade-Relaxed
- Relaxed store (1 location) → Release store
- Relaxed failure ordering (4 CAS) → Acquire failure

## Code Locations Modified

All changes in `src/list.rs`:

1. **Insert path** (207-225): Store to new node + CAS to link it
2. **Harris cleanup** (116-123): CAS to remove marked nodes
3. **Harris-Michael cleanup** (144-151): CAS during traversal
4. **Remove path** (267-280): CAS after marking node for deletion

## Next Steps

Run `stress_test.sh` with write-heavy workloads to see if differences emerge.
