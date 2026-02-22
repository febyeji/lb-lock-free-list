# Get the number of available hardware threads (logical CPUs).
# This is for Linux. For MacOS, use: `$(sysctl -n hw.ncpu)`.
THREADS=$(nproc)

printf "Building...\n"
cargo build --release
cargo build --release --features barrier
cargo build --release --features release-stores
cargo build --release --features cas-acquire
cargo build --release --features upgrade-relaxed

printf "\n=== Baseline: Acquire loads + Release CAS success + Relaxed CAS failure + ONE Relaxed store ===\n"
cargo run --quiet --release -- -r1000 -g3 -dhhs-list -t$THREADS -i10

printf "\n=== Barrier: dmb fences + Relaxed atomics (OCaml-style) ===\n"
cargo run --quiet --release --features barrier -- -r1000 -g3 -dhhs-list -t$THREADS -i10

printf "\n=== Release-Stores: Upgrade Relaxed store → Release ===\n"
cargo run --quiet --release --features release-stores -- -r1000 -g3 -dhhs-list -t$THREADS -i10

printf "\n=== CAS-Acquire: Upgrade CAS failure Relaxed → Acquire ===\n"
cargo run --quiet --release --features cas-acquire -- -r1000 -g3 -dhhs-list -t$THREADS -i10

printf "\n=== Both: Release stores + Acquire CAS failure ===\n"
cargo run --quiet --release --features upgrade-relaxed -- -r1000 -g3 -dhhs-list -t$THREADS -i10
