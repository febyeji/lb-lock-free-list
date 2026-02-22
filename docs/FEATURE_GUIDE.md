# Memory Ordering Feature Guide

## Overview

This benchmark provides **5 feature flags** to test different memory ordering strategies. Each feature makes specific, well-defined changes to the atomic operations.

## Feature Flags

### 1. **`barrier`** - OCaml-Style Explicit Fences

**What it does**: Replaces all Acquire/Release atomics with Relaxed atomics + explicit ARM `dmb` fences

**Changes**:
- All loads: `load(Acquire)` → `dmb ld; load(Relaxed)`
- All stores: `store(Release)` → `store(Relaxed); dmb st`
- All RMW: `fetch_or(AcqRel)` → `dmb ld; fetch_or(Relaxed); dmb st`

**Use case**: Tests explicit memory barriers vs acquire/release semantics

**Build**: `cargo build --release --features barrier`

---

### 2. **`release-stores`** - Upgrade Node Initialization Store

**What it does**: Upgrades the single Relaxed store to Release

**Changes**:
- **1 store** (line 288): `store(Relaxed)` → `store(Release)`
- Everything else unchanged (loads stay Acquire, CAS failures stay Relaxed)

**Use case**: Tests effect of proper node publication with Release-Acquire synchronization

**Build**: `cargo build --release --features release-stores`

---

### 3. **`cas-acquire`** - Upgrade CAS Failure Ordering

**What it does**: Upgrades CAS failure orderings from Relaxed to Acquire

**Changes**:
- **4 CAS operations**: `compare_exchange(..., Release, Relaxed)` → `compare_exchange(..., Release, Acquire)`
  - Insert CAS (line 294-307)
  - Harris cleanup CAS (line 166-171)
  - Harris-Michael cleanup CAS (line 204-209)
  - Remove CAS (line 345-358)
- Everything else unchanged

**Use case**: Tests whether Acquire on failure improves retry efficiency

**Build**: `cargo build --release --features cas-acquire`

---

### 4. **`upgrade-relaxed`** - Both Upgrades Combined

**What it does**: Enables BOTH `release-stores` AND `cas-acquire`

**Implementation**:
```toml
upgrade-relaxed = ["release-stores", "cas-acquire"]
```

**Use case**: Tests combined effect of both upgrades

**Build**: `cargo build --release --features upgrade-relaxed`

**Note**: This is now a **convenience alias** - you can also explicitly use:
```bash
cargo build --release --features "release-stores,cas-acquire"
```

---

### 5. **`cas-stats`** - CAS Success/Failure Tracking

**What it does**: Instruments all CAS operations to count successes and failures

**Output**:
```
=== CAS Statistics ===
Insert CAS:  565098 success, 2 failure (100.00% success rate)
Cleanup CAS: 3 success, 4 failure (42.86% success rate)
Remove CAS:  560032 success, 3 failure (100.00% success rate)
Total:       1125133 success, 9 failure (100.00% overall success rate)
```

**Use case**: Verify CAS failure rates don't explain performance differences

**Build**: `cargo build --release --features cas-stats`

**Combine with other features**:
```bash
cargo build --release --features "cas-stats,cas-acquire"
```

---

## Quick Reference Table

| Feature | Loads | Stores | CAS Failure | Purpose |
|---------|-------|--------|-------------|---------|
| **(none)** | Acquire | 1 Relaxed + rest Release | Relaxed | Baseline |
| `barrier` | dmb+Relaxed | Relaxed+dmb | Relaxed+dmb | Test explicit fences |
| `release-stores` | Acquire | **All Release** | Relaxed | Test Release store effect |
| `cas-acquire` | Acquire | 1 Relaxed + rest Release | **Acquire** | Test Acquire failure effect |
| `upgrade-relaxed` | Acquire | **All Release** | **Acquire** | Test combined effect |
| `cas-stats` | *no change* | *no change* | *no change* | Count CAS operations |

## Code Changes Summary

### Baseline Code (No Features)
```rust
// Loads - ALREADY Acquire (never changed)
let next = node.next.load(Ordering::Acquire);

// ONE Relaxed store during node initialization
node.next.store(cursor.curr, Ordering::Relaxed);

// CAS: Success = Release, Failure = Relaxed
compare_exchange(curr, new, Ordering::Release, Ordering::Relaxed);
```

### With `release-stores`
```rust
// Loads - unchanged
let next = node.next.load(Ordering::Acquire);

// Store upgraded to Release
node.next.store(cursor.curr, Ordering::Release);  // ← Changed

// CAS - unchanged
compare_exchange(curr, new, Ordering::Release, Ordering::Relaxed);
```

### With `cas-acquire`
```rust
// Loads - unchanged
let next = node.next.load(Ordering::Acquire);

// Store - unchanged
node.next.store(cursor.curr, Ordering::Relaxed);

// CAS failure upgraded to Acquire
compare_exchange(curr, new, Ordering::Release, Ordering::Acquire);  // ← Changed
```

### With `upgrade-relaxed` (both)
```rust
// Loads - unchanged
let next = node.next.load(Ordering::Acquire);

// Store upgraded
node.next.store(cursor.curr, Ordering::Release);  // ← Changed

// CAS failure upgraded
compare_exchange(curr, new, Ordering::Release, Ordering::Acquire);  // ← Changed
```

## Testing All Variants

### Quick Test
```bash
./test.sh
```

This runs all 5 variants (baseline + 4 features) on a read-only workload.

### Manual Testing

```bash
# Baseline
cargo run --release -- -r10000 -g1 -dhhs-list -t8 -i10

# Each feature individually
cargo run --release --features barrier -- -r10000 -g1 -dhhs-list -t8 -i10
cargo run --release --features release-stores -- -r10000 -g1 -dhhs-list -t8 -i10
cargo run --release --features cas-acquire -- -r10000 -g1 -dhhs-list -t8 -i10
cargo run --release --features upgrade-relaxed -- -r10000 -g1 -dhhs-list -t8 -i10
```

### Isolating Effects

To measure the effect of each change:

**Effect of Release stores alone**:
```bash
cargo run --release -- -r10000 -g1 -dhhs-list -t8 -i10              # Baseline
cargo run --release --features release-stores -- -r10000 -g1 -dhhs-list -t8 -i10  # +Release stores
```

**Effect of Acquire CAS failure alone**:
```bash
cargo run --release -- -r10000 -g1 -dhhs-list -t8 -i10                    # Baseline
cargo run --release --features cas-acquire -- -r10000 -g1 -dhhs-list -t8 -i10  # +Acquire failure
```

**Combined vs individual effects**:
```bash
# Individual effects
cargo run --release --features release-stores -- ...       # A
cargo run --release --features cas-acquire -- ...  # B

# Combined effect
cargo run --release --features upgrade-relaxed -- ...      # Should ≈ A + B (if additive)
# Or equivalently:
cargo run --release --features "release-stores,cas-acquire" -- ...
```

## Why These Names?

### Previous Problem: "upgrade-relaxed"

The old name was **misleading** because:
- ❌ Sounds like "upgrade ALL Relaxed operations"
- ❌ But it DOESN'T touch Acquire loads (they stay Acquire!)
- ❌ Only upgrades specific Relaxed operations

### New Naming: Clear and Specific

- ✅ **`release-stores`**: Clearly states "stores become Release"
- ✅ **`cas-acquire`**: Clearly states "CAS failures become Acquire"
- ✅ **`upgrade-relaxed`**: Now a convenience alias, but user can use specific features

## Common Combinations

```bash
# Most common: test with CAS statistics
cargo build --release --features "cas-stats,cas-acquire"

# Legacy compatibility: upgrade-relaxed still works
cargo build --release --features upgrade-relaxed  # Same as release-stores + cas-acquire

# Test Release stores + stats
cargo build --release --features "release-stores,cas-stats"
```

## Migration Guide

If you were using the old `upgrade-relaxed` feature:

**Old way** (still works):
```bash
cargo build --release --features upgrade-relaxed
```

**New way** (more explicit):
```bash
cargo build --release --features "release-stores,cas-acquire"
```

Or use individual features to isolate effects:
```bash
cargo build --release --features release-stores        # Just the store upgrade
cargo build --release --features cas-acquire   # Just the CAS upgrade
```

## See Also

- `TESTING_GUIDE.md` - Complete guide for running tests
- `VARIANT_COMPARISON.md` - Performance comparison of variants
- `CORRECTED_ANALYSIS.md` - Explanation of what each change does
