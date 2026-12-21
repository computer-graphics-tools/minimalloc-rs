# minimalloc-rs

A pure-Rust port of [MiniMalloc](https://github.com/google/minimalloc), a
lightweight static memory allocator for hardware-accelerated machine learning
(Moffitt, ASPLOS 2023). Given buffers with lifespans and sizes, it finds an
offset for each so that buffers live at the same time never overlap and the
peak memory stays within a capacity.

The port follows MiniMalloc `4149a91` line by line: on upstream's benchmark
suite it returns byte-identical solutions to the C++ solver, and upstream's
own Python test suite runs unmodified against this crate's Python extension.

## Usage

```toml
[dependencies]
minimalloc-rs = "0.1"
```

```rust
use minimalloc::{Buffer, Interval, Problem, Solver, ValidationResult, validate};

let problem = Problem {
    buffers: vec![
        Buffer::new("b0", Interval::new(0, 3), 4),
        Buffer::new("b1", Interval::new(3, 9), 4),
        Buffer::new("b2", Interval::new(0, 9), 4),
        Buffer::new("b3", Interval::new(9, 21), 4),
        Buffer::new("b4", Interval::new(0, 21), 4),
    ],
    capacity: 12,
};
let solution = Solver::default().solve(&problem)?;
assert_eq!(solution.offsets, [8, 8, 4, 4, 0]);
assert_eq!(validate(&problem, &solution)?, ValidationResult::Good);
# Ok::<(), minimalloc::Error>(())
```

`from_csv` / `to_csv` read and write MiniMalloc's CSV format, `sweep` exposes
the preprocessing, and `SolverParams` toggles the individual search
techniques. Unlike the C++ library, invalid input (for example an empty
lifespan or a zero alignment) is rejected with an `Error` instead of being
undefined behavior.

## Performance

On upstream's 11 challenging benchmarks the port is about 19% faster than
the C++ solver overall: 13.5 s in total against 16.4 s, a geometric-mean
time ratio of 0.81. Both produce byte-identical outputs:

| Benchmark | C++ (s) | Rust (s) | Rust / C++ |
| --- | ---: | ---: | ---: |
| A | 2.94 | 2.51 | 0.85 |
| B | 1.95 | 1.35 | 0.69 |
| C | 0.35 | 0.27 | 0.76 |
| D | 1.58 | 1.23 | 0.78 |
| E | 1.91 | 1.44 | 0.75 |
| F | 2.62 | 2.51 | 0.96 |
| G | 0.53 | 0.52 | 0.99 |
| H | 0.78 | 0.79 | 1.02 |
| I | 2.81 | 1.94 | 0.69 |
| J | 0.54 | 0.51 | 0.93 |
| K | 0.38 | 0.40 | 1.05 |

How the numbers were measured:

- **Hardware:** an Apple M5 Max.
- **Runs:** the median end-to-end wall time of 5 runs per benchmark, with
  default solver parameters. The C++ and Rust runs alternated.
- **C++:** upstream's CLI at `4149a91`, built with CMake in Release mode by
  Apple clang 21.
- **Rust:** an equivalent CLI built on this crate with the default
  `release` profile.

## Python

The `bindings-pyo3` feature builds `minimalloc._minimalloc`, the module
upstream's Python package wraps, through
[`mirai-bindings`](https://crates.io/crates/mirai-bindings).
`bindings/python` packages it with upstream's unmodified `minimalloc` Python
sources:

```sh
uv sync --project bindings/python --extra test
scripts/fetch-upstream.sh   # upstream MiniMalloc at the ported revision
uv run --no-sync --project bindings/python python -m pytest -p scripts.upstream_windows_paths external/minimalloc/python/tests
```

## Swift and Kotlin

The `bindings-uniffi` feature exports the solver through
[UniFFI](https://mozilla.github.io/uniffi-rs/). The exported API is:

- **Records:** `Buffer`, `Problem`, `Solution` and `SolverParams`.
- **Classes:** `Solver`, with `solve`, `computeIrreducibleInfeasibleSubset`,
  `backtracks` and `cancel`.
- **Functions:** `validate`, `fromCsv` and `toCsv`.
- **Errors:** thrown as `MiniMallocError` in Swift and
  `MiniMallocException` in Kotlin.

`SolverParams.preorderingHeuristics` has no default. Pass
`["WAT", "TAW", "TWA"]` to match the Rust defaults.

The Swift package at the repository root wraps a binary target that you build
first. It covers macOS, iOS and the iOS simulator:

```sh
scripts/build-swift.sh   # bindings/swift/minimallocFFI.xcframework + generated sources
swift test
```

`scripts/test-kotlin.sh` generates the Kotlin package `minimalloc` and builds
the host library. It then runs `bindings/kotlin/MiniMallocTest.kt` with
`kotlinc` and JNA.

## Releasing

Bump `version` in `Cargo.toml`, merge, and push a `v<version>` tag. The
`Release` workflow runs CI, publishes to crates.io through trusted publishing
and creates the GitHub release. CI currently runs on macOS only.

## License

This crate's own code is MIT licensed ([LICENSE](https://github.com/computer-graphics-tools/minimalloc-rs/blob/main/LICENSE)). The solver is a port
of MiniMalloc, Copyright 2023 Google LLC, and the Python package sources are
copied from it, under the Apache License 2.0 ([LICENSE-APACHE](https://github.com/computer-graphics-tools/minimalloc-rs/blob/main/LICENSE-APACHE)).
