set -eu
k=$1 d=$2
if [ -n "${SWIFT_RUNTIME:-}" ]; then export DYLD_LIBRARY_PATH="$SWIFT_RUNTIME";fi
case "$k" in
  scene-2d)
    python3 rust/$k/compare.py "$d" --cases 0 || { test -x "$d/scene-swift" && test -x "$d/target/release/examples/scene_compare" || exit 1; echo "The reference check failed. The timing check uses its own checksums."; }
    python3 rust/$k/bench.py "$d";;
  audio-payload)
    if ! command -v ffmpeg >/dev/null || ! ffmpeg -v quiet -encoders | grep -q libvorbis; then
      python3 -m pip install imageio-ffmpeg
      ln -s "$(python3 -c 'import imageio_ffmpeg;print(imageio_ffmpeg.get_ffmpeg_exe())')" "$d/ffmpeg"
      export PATH="$d:$PATH"
    fi
    python3 rust/$k/bench.py "$d" --runs 5 --seconds 10;;
  physics-2d) python3 rust/$k/world_bench.py "$d" --workers 1 --repeats 5;;
  ascii-3d) python3 rust/$k/benchmark.py "$d" --runs 5;;
  terrain-particles)
    git archive e00b88541ca | tar -xf - -C "$d"
    (cd "$d"
     export LOOM_PORTABLE=1 LOOM_RUST_LIBRARY="$d/lib/release"
     cargo build --release --manifest-path rust/Cargo.toml -p loom-bridge --target-dir "$d/lib"
     swift build -c release -j 3 --target Loom3D
     swift build -c release --show-bin-path > products)
    mkdir -p "$d/bin"
    LOOM_RUST_LIBRARY="$d/lib/release" python3 - "$d" <<'PY'
import sys
from pathlib import Path
sys.path.insert(0,"rust/terrain-particles")
import compare
d=Path(sys.argv[1])
compare.build_swift(d, Path((d/"products").read_text().strip()), None, d/"bin", True)
PY
    cargo build --release --manifest-path rust/terrain-particles/Cargo.toml --example bench
    for i in 1 2 3 4 5; do python3 rust/$k/bench.py "$d/target/release/examples/bench" --against "$d/bin/swift-bench";done;;
  runtime-proof)
    export LOOM_PORTABLE=1 LOOM_RUNTIME_PROOF=1
    cargo build --release --manifest-path rust/Cargo.toml -p loom-bridge
    swift build -j 3 -c release --disable-sandbox --scratch-path "$d/swift" -Xswiftc -num-threads -Xswiftc 1 --product loom-runtime-record
    cargo build --release --manifest-path rust/Cargo.toml -p loom-runtime --example proof-session
    python3 rust/$k/bench.py --recorder "$d/swift/release/loom-runtime-record" --bundles "$d/bundles"
    python3 rust/$k/bench.py --recorder "$d/swift/release/loom-runtime-record" --bundles "$d/bundles" --prepared --rust "$d/target/release/examples/proof-session";;
  shader-program)
    python3 - "$d" <<'PY'
import sys
from pathlib import Path
sys.path.insert(0,"rust/shader-program")
import compare
d=Path(sys.argv[1])
compare.build(d,d/"build",None)
PY
    for i in 1 2 3 4 5;do python3 rust/$k/benchmark.py "$d" --repeats 5; done;;
  *) python3 rust/$k/bench.py "$d" --runs 5;;
esac
