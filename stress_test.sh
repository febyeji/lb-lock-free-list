#!/bin/bash
# More stressful benchmark to expose memory ordering differences
# - Higher write ratio to create contention
# - Larger key range to reduce cache effects
# - Longer duration to reduce variance

THREADS=8
RUNS=5

echo "=========================================="
echo "Stress Test: Memory Ordering Benchmarks"
echo "=========================================="
echo ""

# Test 1: Read-write workload (50% reads, 50% writes)
echo "=== Test 1: Read-Write Workload (g1, r10000, 20s) ==="
echo ""

echo "Baseline (Acquire/Release):"
for i in $(seq 1 $RUNS); do
    cargo run --quiet --release -- -r10000 -g1 -dhhs-list -t$THREADS -i20 2>&1 | grep "ops/s:"
done

echo ""
echo "Barrier (Relaxed + fences):"
for i in $(seq 1 $RUNS); do
    cargo run --quiet --release --features barrier -- -r10000 -g1 -dhhs-list -t$THREADS -i20 2>&1 | grep "ops/s:"
done

echo ""
echo "Upgrade-Relaxed (all Acq/Rel):"
for i in $(seq 1 $RUNS); do
    cargo run --quiet --release --features upgrade-relaxed -- -r10000 -g1 -dhhs-list -t$THREADS -i20 2>&1 | grep "ops/s:"
done

echo ""
echo "=== Test 2: Write-Heavy Workload (g0, r10000, 20s) ==="
echo ""

echo "Baseline (Acquire/Release):"
for i in $(seq 1 $RUNS); do
    cargo run --quiet --release -- -r10000 -g0 -dhhs-list -t$THREADS -i20 2>&1 | grep "ops/s:"
done

echo ""
echo "Barrier (Relaxed + fences):"
for i in $(seq 1 $RUNS); do
    cargo run --quiet --release --features barrier -- -r10000 -g0 -dhhs-list -t$THREADS -i20 2>&1 | grep "ops/s:"
done

echo ""
echo "Upgrade-Relaxed (all Acq/Rel):"
for i in $(seq 1 $RUNS); do
    cargo run --quiet --release --features upgrade-relaxed -- -r10000 -g0 -dhhs-list -t$THREADS -i20 2>&1 | grep "ops/s:"
done

echo ""
echo "=== Test 3: Different List Implementations ==="
echo ""

for LIST in hlist hmlist hhs-list; do
    echo "Testing $LIST (g1, r10000, 15s):"
    echo "  Baseline:"
    cargo run --quiet --release -- -r10000 -g1 -d$LIST -t$THREADS -i15 2>&1 | grep "ops/s:"
    echo "  Barrier:"
    cargo run --quiet --release --features barrier -- -r10000 -g1 -d$LIST -t$THREADS -i15 2>&1 | grep "ops/s:"
    echo "  Upgrade-Relaxed:"
    cargo run --quiet --release --features upgrade-relaxed -- -r10000 -g1 -d$LIST -t$THREADS -i15 2>&1 | grep "ops/s:"
    echo ""
done
