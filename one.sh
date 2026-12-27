set -eu
k=$1 d=$2
if [ -n "${SWIFT_RUNTIME:-}" ]; then export DYLD_LIBRARY_PATH="$SWIFT_RUNTIME";fi
case "$k" in
  terrain-particles)
    git archive e00b88541ca | tar -xf - -C "$d"
    mkdir -p "$d/TerrainBench" "$d/bin"
    cp rust/terrain-particles/reference/Bench.swift "$d/TerrainBench/Bench.swift"
    (cd "$d"
     export LOOM_PORTABLE=1 LOOM_RUST_LIBRARY="$d/lib/release"
     sed -i '' 's/\.macOS(\.v10_13)/.macOS(.v10_15)/g' Package.swift
     cat >> Package.swift <<'SWIFT'

package.targets.append(.executableTarget(name: "TerrainBench", dependencies: ["Loom3D", "LoomCore"], path: "TerrainBench", linkerSettings: rustLink))
package.products.append(.executable(name: "TerrainBench", targets: ["TerrainBench"]))
SWIFT
     cargo build --release --manifest-path rust/Cargo.toml -p loom-bridge --target-dir "$d/lib"
     swift build --disable-sandbox -c release -j 3 -Xswiftc -enable-testing --product TerrainBench
     cp .build/release/TerrainBench bin/swift-bench)
    cargo build --release --manifest-path rust/terrain-particles/Cargo.toml --example bench
    for i in 1 2 3 4 5; do python3 rust/$k/bench.py "$d/target/release/examples/bench" --against "$d/bin/swift-bench";done;;
  runtime-proof)
    export LOOM_PORTABLE=1 LOOM_RUNTIME_PROOF=1
    sed -i '' 's/\.macOS(\.v10_13)/.macOS(.v10_15)/g' Package.swift
    cargo build --release --manifest-path rust/Cargo.toml -p loom-bridge
    swift build -j 3 -c release --disable-sandbox --scratch-path "$d/swift" -Xswiftc -num-threads -Xswiftc 1 --product loom-runtime-record
    cargo build --release --manifest-path rust/Cargo.toml -p loom-runtime --example proof-session
    python3 rust/$k/bench.py --recorder "$d/swift/release/loom-runtime-record" --bundles "$d/bundles"
    python3 rust/$k/bench.py --recorder "$d/swift/release/loom-runtime-record" --bundles "$d/bundles" --prepared --rust "$d/target/release/examples/proof-session";;
esac
