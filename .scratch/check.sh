#!/bin/bash
# Runs every check of the main workspace: builds the tests once, then runs the
# test binaries side by side, together with clippy, the doc tests, and formatting.
cd "$(dirname "$0")/.." || exit 1
out=$(mktemp -d); export out; start=$SECONDS
cargo test --workspace --no-run --message-format=json 2>"$out/build.err" |
  jq -r 'select(.reason=="compiler-artifact" and .profile.test and .executable!=null)|.manifest_path,.executable' >"$out/bins"
[ "${PIPESTATUS[0]}" = 0 ] || { tail -40 "$out/build.err"; exit 1; }
run() {
  cd "$(dirname "$1")" || exit 1
  CARGO_MANIFEST_DIR=$PWD timeout 500 "$2" >"$out/$(basename "$2").log" 2>&1
  echo "$? $(basename "$2")" >>"$out/status"
}
part() { name=$1; shift; "$@" >"$out/$name.txt" 2>&1; echo "$? $name" >>"$out/status"; }
export -f run
part clippy cargo clippy --workspace --all-targets -- -D warnings &
part doc cargo test --workspace --doc &
part fmt cargo fmt --check &
part prettier npm run -s format:check &
xargs -d '\n' -n2 -P6 bash -c 'run "$0" "$1"' <"$out/bins"
wait
echo "$((SECONDS - start))s, $(($(wc -l <"$out/bins") / 2)) test binaries, logs in $out"
cat "$out"/*.log | awk '/^test result/{p+=$4;f+=$6}END{print p" passed, "f" failed"}'
echo "not zero (prettier 1 is known, two files under gui/):"; grep -v '^0 ' "$out/status"
grep -h 'FAILED\|panicked' "$out"/*.log | head -20
