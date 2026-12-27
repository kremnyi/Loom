set -eu
k=$1 d=$2
if [ -n "${SWIFT_RUNTIME:-}" ]; then export DYLD_LIBRARY_PATH="$SWIFT_RUNTIME";fi
case "$k" in
  terrain-particles)
    git archive e00b88541ca | tar -xf - -C "$d"
    (cd "$d"
     export LOOM_PORTABLE=1 LOOM_RUST_LIBRARY="$d/lib/release"
     cargo build --release --manifest-path rust/Cargo.toml -p loom-bridge --target-dir "$d/lib"
     swift build -c release -j 3 -Xswiftc -enable-testing --target Loom3D
     swift build -c release --show-bin-path > products)
    mkdir -p "$d/bin"
    LOOM_RUST_LIBRARY="$d/lib/release" python3 - "$d" <<'PY'
import sys
from pathlib import Path
sys.path.insert(0,"rust/terrain-particles")
p=Path('rust/terrain-particles/compare.py')
s=p.read_text()
a=s.index('    run_swiftc(\n',s.index('def build_swift('))
s=s[:a]+s[s.index('    if build_bench:',a):]
s=s.replace('targets = SWIFT_MODULES','targets = SWIFT_MODULES + ("LoomAsepriteImport","LoomTiledImport","LoomCompiler")')
s=s.replace('link_args: list[str | Path] = [*objects]', 'link_args: list[str | Path] = [*objects, "-lz"]')
p.write_text(s)
import compare
d=Path(sys.argv[1])
compare.build_swift(d, Path((d/"products").read_text().strip()), None, d/"bin", True)
PY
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
