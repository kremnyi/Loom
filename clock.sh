set -eu
d="$RUNNER_TEMP/clock-test"
mkdir -p "$d"
crate=rust/animation-clock
python3 - "$d" <<'PY'
from pathlib import Path
import sys
p=Path("rust/animation-clock/bench.py")
code=p.read_text()
p.write_text(code[:code.index('results = ')]+'\n')
PY
python3 "$crate/bench.py" "$d"
cp "$d/target/release/examples/bench" "$d/base"
cargo build --release --example compare --manifest-path "$crate/Cargo.toml" --target-dir "$d/target"
cp "$d/target/release/examples/compare" "$d/before"
python3 - <<'PY'
from pathlib import Path
p=Path("rust/animation-clock/src/timing.rs")
s=p.read_text()
anchor="    pub fn progress(&self, elapsed: f64)"
assert s.count(anchor)==1
p.write_text(s.replace(anchor,"    #[inline(always)]\n"+anchor))
PY
cargo build --release --example bench --example compare --manifest-path "$crate/Cargo.toml" --target-dir "$d/target"
cp "$d/target/release/examples/bench" "$d/after"
for i in 1 2 3 4 5; do
  for v in swift-bench base after;do
    echo "$v $i"
    /usr/bin/time -l "$d/$v"
  done
done
cargo test --release --locked --manifest-path "$crate/Cargo.toml" --target-dir "$d/target"
python3 - "$d" <<'PY'
from pathlib import Path
import sys
p=Path("rust/animation-clock/compare.py")
s=p.read_text()
s=s.replace("rng.shuffle(lines)",'''rng.shuffle(lines)
Path(args.out / "cases").write_text("\\n".join(lines)+"\\n")''')
p.write_text(s)
PY
python3 "$crate/compare.py" "$d/check" --random 10000 --grouped 3000 || echo 'Swift comparison failed'
"$d/before" <"$d/check/cases" >"$d/before.out"
"$d/target/release/examples/compare" <"$d/check/cases" >"$d/after.out"
cmp "$d/before.out" "$d/after.out"
echo "Same Rust answers"
