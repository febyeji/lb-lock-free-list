# CP Benchmark Results with Write Contention

## Test Configuration
- Platform: macOS (Apple Silicon)
- Threads: 8
- Key Range: 10,000 (except g3 which used 1,000)
- Duration: 10 seconds per run
- Runs: 5 per configuration

## Summary Results

| Workload | Baseline | Barrier | Upgrade-Relaxed | Barrier vs Base | Upgrade vs Base |
|----------|----------|---------|-----------------|-----------------|-----------------|
| **Read-Only (g3)** | 11,316,342 | 11,291,533 | 11,355,426 | -0.22% | +0.35% |
| **Read-Intensive (g2)** | 320,649 | 344,323 | 373,531 | **+7.38%** | **+16.49%** |
| **Mixed (g1)** | 373,914 | 440,347 | 451,174 | **+17.76%** | **+20.66%** |
| **Write-Heavy (g0)** | 507,489 | 460,627 | 439,882 | **-9.23%** | **-13.32%** |

## Key Findings

### 1. **Read-Only Workload (g3): No Significant Difference**
- All three variants perform within 1% of each other
- Memory ordering doesn't matter when there are no writes
- **Expected behavior**: Synchronization overhead minimal without concurrent modifications

### 2. **Write-Heavy Workload (g0): Baseline is FASTEST**
- Barrier: **9.23% slower** than baseline
- Upgrade-Relaxed: **13.32% slower** than baseline
- **Surprising result**: Mixed orderings (Acq/Rel + Relaxed) outperform uniform approaches
- **Why?**: Relaxed stores in insert path (`node.next.store`) avoid unnecessary synchronization

### 3. **Mixed Workload (g1): Stronger Orderings FASTER**
- Barrier: **17.76% faster** than baseline
- Upgrade-Relaxed: **20.66% faster** than baseline
- **Most surprising result!** Stronger orderings improve performance significantly
- **Possible explanation**: Better synchronization reduces failed CAS retries

### 4. **Read-Intensive (g2): Similar Pattern to Mixed**
- Barrier: **7.38% faster**
- Upgrade-Relaxed: **16.49% faster**
- Benefits of stronger orderings scale with read ratio

## Detailed Analysis

### Why Stronger Orderings Can Be Faster (g1, g2)

The counterintuitive result where upgrade-relaxed *outperforms* baseline suggests:

1. **Reduced retry overhead**: Stronger failure orderings (Acquire vs Relaxed) in CAS operations may provide better visibility of concurrent modifications, reducing spurious CAS failures

2. **Better speculation**: Acquire loads prevent speculative execution from reading stale data, potentially reducing pipeline flushes

3. **Platform-specific**: Apple Silicon's aggressive out-of-order execution may benefit from clearer memory ordering hints

### Why Baseline Wins on Write-Heavy (g0)

Pure write workload favors relaxed orderings because:

1. **Less synchronization overhead**: Relaxed store in insert path (`node.next.store(cursor.curr, Relaxed)`) doesn't impose ordering constraints

2. **High contention**: With 100% writes, CAS operations already provide necessary synchronization; additional ordering on failure path adds overhead

3. **No read-after-write benefit**: Readers aren't present to benefit from stronger orderings

### High Variance in Some Workloads

Note the high variance in g1 and g2 results:
- g1 Baseline: First run (236k) is outlier, others (348k-435k)
- g2 Baseline: Wide spread (251k-407k)

This suggests:
- JIT warm-up effects
- OS scheduling interference
- Cache state variations

**Recommendation**: Use longer runs (20-30s) and more samples (10+) for production benchmarks

## Implications

### For the cp benchmark:

1. **Write contention is essential**: Read-only workloads don't stress memory ordering
2. **Mixed workloads show largest effects**: g1 (50/50) shows 20% performance difference
3. **Trade-offs are workload-dependent**: No single "best" ordering strategy

### For the upgrade-relaxed variant:

The new variant successfully measures the cost of strengthening Relaxed→Acquire/Release:
- **Positive** on read-heavy workloads (+7% to +21%)
- **Negative** on write-heavy workloads (-13%)
- **Neutral** on read-only workloads (±0.5%)

### Memory Ordering Strategy Recommendations

Based on these results:

| Use Case | Recommendation |
|----------|----------------|
| Read-dominated | Upgrade-Relaxed (strongest orderings) |
| Balanced read-write | Upgrade-Relaxed or Barrier |
| Write-dominated | Baseline (mixed orderings) |
| Read-only | Any (no significant difference) |

## Platform Considerations

These results are specific to **macOS/Apple Silicon**. The original benchmark targets Ubuntu/Neoverse-N1, which may show different patterns:

- Server ARM cores have different cache hierarchies
- Linux scheduler may behave differently under high contention
- Different CPU microarchitectures may penalize/benefit different orderings

## Next Steps

1. **Run on target platform** (Ubuntu/Neoverse-N1) for authoritative results
2. **Increase sample size**: 10+ runs with 20+ second duration
3. **Test other data structures**: HashMap, NMTree may show different patterns
4. **Profile with perf**: Understand cache misses, pipeline stalls, CAS success rates
5. **Vary thread counts**: Test scalability from 2-32 threads
