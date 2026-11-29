# JS engine spike (M1, ADR 0007)
Standalone experiment (not part of the workspace, not built by CI). Compares QuickJS (`rquickjs`), Boa and
Node's `vm` for running AI-written authoring scripts deterministically, and checks TypeScript stripping with
`oxc_transformer` (same `=0.152.0` family as the checker's oxc dependencies).

```sh
cd tools/spikes/js-engine
cargo build --release --features quickjs --bin quickjs && ./target/release/quickjs      # determinism, speed, limits
cargo build --release --features boa --bin boa && ./target/release/boa
node node-bench.mjs                                                                      # Node vm baseline
cargo build --release --features ts --bin tsstrip && ./target/release/tsstrip            # TS -> JS
./target/release/quickjs conf.js > q.json; ./target/release/boa conf.js > b.json; node cmp.js   # 45 probes vs V8
```
Results and the recommendation are in docs/adr/0007-js-engine-for-staging.md.
