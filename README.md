# tinyexpr-rs

A safe, dependency-free Rust port of [codeplea/tinyexpr](https://github.com/codeplea/tinyexpr), pinned to **v1.1.1** (`6d2233ce14dca063994708a91b3b98e24e8aa0c3`). The zlib licence is retained at crate-root `LICENSE` and `upstream/LICENSE`.

## Why this port

Upstream is a compact recursive-descent expression parser/compiler/evaluator with a real smoke suite. The only direct Rust port found during selection was incomplete and unmaintained. The full selection rationale appears first in [PORTING.md](PORTING.md).

## Rust API

```rust
use std::cell::Cell;
use tinyexpr_rs::{Variable, compile, interp};

assert_eq!(interp("2+2*2")?, 6.0);

let x = Cell::new(3.0);
let y = Cell::new(4.0);
let bindings = [Variable::new("x", &x), Variable::new("y", &y)];
let expression = compile("sqrt(x*x + y*y)", &bindings)?;
assert_eq!(expression.eval(), 5.0);
x.set(6.0);
y.set(8.0);
assert_eq!(expression.eval(), 10.0);

# Ok::<(), tinyexpr_rs::Error>(())
```

Compiled expressions borrow their variables and callbacks, so repeated evaluation observes changed `Cell` values. `Variable::function` registers functions of arity 0–7 using `Fn(&[f64]) -> f64`; ordinary Rust closures capture context without raw pointers. The `pure` flag controls compile-time constant folding and must not be set for stateful or side-effecting callbacks.

`CompileOptions` exposes both upstream compile-time choices at runtime: right-associative powers and natural-log `log`. `compile_bytes_with_options` preserves arbitrary bytes, embedded NUL behavior, and byte error offsets.

## Build and test

```sh
cargo test -j 2                 # upstream smoke, C differential, and generated tests
cargo clippy -j 2 --all-targets -- -D warnings
make test                       # builds all four C oracle variants first
make benchmark                  # fair optimized C/Rust compile and evaluation benchmarks
```

The library has no dependencies, build script, C linkage, or unsafe code. Every Rust target uses `#![forbid(unsafe_code)]`. Four C oracles compare default/right-power/natural-log/combined behavior without FFI.

A raw C ABI is intentionally not exported because it would require unsafe pointers. The original C implementation remains in `upstream/` for testing and benchmarks.

See [PORTING.md](PORTING.md) for architecture, complete validation evidence, behavior distinctions, unsafe-free proof, and measured results.

## How this port was made

An AI coding agent running an open-weight model wrote this port, and a separate AI review checked it: unsafe-free on
every target, differential tests against the unmodified C original (vendored in `upstream/`), clippy clean, and
benchmarks re-run. See `PORTING.md` for the behaviour differences. Issues and corrections are welcome.
