# Criterion baselines

`criterion.json` stores the mean of every Criterion benchmark on the reference
machine (MacBook Pro M1 Pro, 16 GB). CI (`.github/workflows/bench.yml`) runs the
same benches nightly and on PRs labelled `perf`, then compares with this file;
a benchmark more than 20 % slower fails the job.

The format is a flat `{ "<group>/<bench>": <mean ns> }` map (Criterion's
`new/estimates.json`). It plays the role critcmp's exported JSON would, without
needing the extra binary on the runner.

Regenerate after an intentional change (on the reference Mac):

```sh
cargo bench -p pdf -p search -p store -p typst-tools -p vcs
TW_COMPONENTS_DIR=$TW_DEMO_DIR/data/components cargo bench -p typst-engine
python3 bench/baselines/compare.py --save
```

Check locally (before pushing) with `python3 bench/baselines/compare.py`; the
Criterion output dir defaults to `$CARGO_TARGET_DIR/criterion`.
