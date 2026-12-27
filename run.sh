set -eu
top=$PWD
out="$RUNNER_TEMP/products"
mkdir -p "$out/target"
export CARGO_TARGET_DIR="$out/target"
export LOOM_RUST_LIBRARY="$out/target/release"
for k in "$@"; do
  d="$out/$k"
  mkdir -p "$d"
  test -e "$d/target" || ln -s "$out/target" "$d/target"
  echo "== $k =="
  if (set -e; bash ../one.sh "$k" "$d") > "../results/$k" 2>&1; then
    tail -45 "../results/$k"
  else
    echo "$k failed"
    tail -25 "../results/$k"
    echo "$k" >> ../results/incomplete
  fi
done
