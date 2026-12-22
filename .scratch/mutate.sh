#!/bin/bash
# usage: mutate.sh <slot> ; reads mutants "name|file|python-old|python-new|test args" from $S/mutants.<slot>
S=${SCRATCH:?a scratch directory}; R=/home/steffenk/projects/hone; W=$S/mut$1
mkdir -p $W/crates; cp $R/Cargo.toml $R/Cargo.lock $W/; ln -sfn $R/schemas $W/schemas
sed -i 's/^members = .*/members = ["crates\/hone-node","crates\/hone-protocol","crates\/hone-server","crates\/hone-store"]/' $W/Cargo.toml
sync() { for c in node protocol server store; do rsync -a --delete $R/crates/hone-$c $W/crates/; done; find $W/crates -name '*.rs' -exec touch {} +; }
sync; cd $W; export CARGO_TARGET_DIR=$W/target
t() { timeout 170 cargo test -q -p hone-store -p hone-server -p hone-node $1 >$W/log 2>&1; }
t "" && echo "[$1] baseline passes" || { echo "[$1] BASELINE FAILS"; tail -30 $W/log; exit 1; }
python3 -I $R/.scratch/mutants.py $1 list | while read -r name; do
  sync; python3 -I $R/.scratch/mutants.py $1 apply "$name" $W || { echo "[$1] $name: NOT APPLIED"; continue; }
  if t ""; then echo "[$1] $name: SURVIVED"; else
    grep -q "^error\[" $W/log && echo "[$1] $name: does not compile" || echo "[$1] $name: killed ($(grep -h -- '--- FAILED' $W/log | tr '\n' ' '))"; fi
done
