# Porting tinyexpr to safe Rust

## Selection and rationale (chosen before implementation)

**Pick: [codeplea/tinyexpr](https://github.com/codeplea/tinyexpr), tag `v1.1.1`.**

This candidate was selected because it satisfies every constraint and is a useful complement to the earlier data-format ports:

- **Permissive licence:** upstream is zlib-licensed. The licence will be retained at crate root and under `upstream/`.
- **Small, self-contained C library:** the implementation is a single recursive-descent expression parser/compiler/evaluator in `tinyexpr.c` plus `tinyexpr.h`, comfortably below the 3,000-line limit even when its test and example sources are included.
- **Real upstream test suite:** `smoke.c` and `minctest.h` provide a substantial behavior suite covering parsing, precedence, functions, variables, closures, optimization, and error positions.
- **Public and reproducible:** tag `v1.1.1` is available upstream and pins a fixed C reference for differential tests and fair benchmarks.
- **No maintained complete safe-Rust port:** the direct `kondrak/tinyexpr-rs` project and its `tinyexpr` crate describe themselves as a work in progress; the crate was last published in 2017 and lacks complete variable/closure and optimization support. The repository's last code push was in 2023. No maintained, complete, safe Rust port of upstream v1.1.1 was found during selection on 2026-12-15. This port will not use that work or any FFI bindings.
- **Good portfolio fit:** exact parser state, floating-point evaluation, user functions, and compiled-expression reuse provide different challenges from JSON/TOML tokenization while remaining practical to test exhaustively against C.

## Upstream provenance and scope

The implementation uses the complete unmodified `v1.1.1` archive, annotated tag object `f5835a6295782d482c8e41b21feaa14615798de8`, commit `6d2233ce14dca063994708a91b3b98e24e8aa0c3`. See `UPSTREAM.md`. The core and smoke suite total 2,064 lines. The zlib licence is retained verbatim at crate-root `LICENSE` and `upstream/LICENSE`.

The port covers parsing, all builtins and combinatorics, variables, functions and closures of arity 0–7, constant folding, both power associativity modes, both `log` modes, error positions, arbitrary byte input, and repeated evaluation. A raw C ABI and the pointer-oriented `te_print` output are not exported; `Expr` implements structural Rust `Debug` instead.

## Approach

| C mechanism | Safe Rust representation |
| --- | --- |
| Variable-length `te_expr` nodes and child pointers | Owned `Expr::{Constant, Variable, Call}` enum with `Vec` arguments |
| `const double *bound` | Borrowed `Cell<f64>` read on every evaluation |
| Function pointers and `void *context` | Borrowed `Fn(&[f64]) -> f64` callbacks and captured Rust environments |
| `TE_FUNCTION0..7` / `TE_CLOSURE0..7` | `Variable::function` with explicit arity and purity |
| `TE_FLAG_PURE` | `pure` callback flag controlling constant folding |
| `TE_POW_FROM_RIGHT`, `TE_NAT_LOG` | Runtime `CompileOptions` |
| Manual allocation/free | Ownership and an iterative destructor |
| `te_compile` error out-parameter | `Error { position, kind }` returned through `Result` |
| `te_eval` recursion | Iterative postorder evaluation with a shared value stack |
| Recursive optimizer | Iterative postorder rebuild that leaves impure subtrees untouched |

The tokenizer and recursive-descent grammar preserve manual numeric accumulation and `pow(10, exponent)` scaling, hexadecimal rules, incomplete exponents, ASCII identifiers and whitespace, user-before-builtin lookup, unary-prefix quirks, function-call syntax, eager logical operators, and exact scanner-based error positions.

Consecutive opening parentheses and unary functions use iterative fast paths with the same logical depth accounting. Grammar-continuation helpers preserve suffixes such as `( (1),2)` in both power modes. Iterative optimization, evaluation, and destruction prevent parser-accepted deep trees from overflowing Rust test threads. These changes do not alter the AST semantics, as shown by full-state differential tests through depth 512 and beyond the guard.

## Test coverage

Run everything with `cargo test -j 2` or `make test`. There are **31 Rust tests**, all passing on the reference machine.

### Upstream smoke coverage

`tests/upstream.rs` covers all 15 upstream groups: results, syntax errors, NaNs, infinities, variables, math functions, dynamic functions, closures, optimization, powers, combinatorics, logic, depth, 5,000 generated numbers, and locale-independent forms. The upstream absolute tolerance is used where appropriate.

Additional regressions cover nested-parenthesis suffixes, positive zero from integer-negated logical results, deterministic eager evaluation, and pure/impure custom callbacks.

### Full C differential tests

The `Makefile` builds four C oracles: default, `TE_POW_FROM_RIGHT`, `TE_NAT_LOG`, and both options. Hex-framed subprocess I/O avoids unsafe FFI.

`tests/differential.rs` compares:

- Exact non-NaN result bits and NaN classification (NaN payloads are not treated as significant).
- Syntax/depth error positions, including `-1` and zero-to-one clamping.
- Whether the optimized root is constant.
- Repeated evaluation after changing bound variables and closure context.
- All four modes on curated valid/malformed expressions and depth boundaries.
- Custom arities 0–7, closures, pure/impure functions, arbitrary bytes, and embedded NUL.

### Generated and fuzz-style tests

`tests/property.rs` adds deterministic comparisons against C:

- 5,000 numeric forms in each of four modes (20,000 comparisons).
- 500 structured expressions plus 500 character mutations in each mode (4,000 comparisons).
- 400 generated variable/callback/closure expressions.
- Upstream's independent 5,000-number smoke generator is also ported directly.

`tests/audit_differential.rs` runs a fixed-seed differential fuzz suite of 62,000 cases against the C oracle (structured and mutated expressions in every mode, through every public entry point); the seed is printed on failure.

This testing found and fixed two real edge cases: integer-negated logical results produce positive zero, and right/left power modes need distinct suffix handling during low-stack parenthesis parsing.

## Behavior distinctions

No remaining parser, numeric-result, constant-folding, or error-position difference is known for defined C behavior on the reference platform. The following API distinctions are intentional:

- `interp`/`compile` return `Result` instead of reporting errors through NaN and an output pointer. Differential adapters map Rust errors back to C's NaN representation for comparison.
- Logical operators and comma remain eager, but Rust evaluates siblings left-to-right. C leaves sibling evaluation order unspecified, so exact side-effect ordering is not a C compatibility guarantee. `test_eager_arguments_and_deterministic_rust_order` pins the Rust behavior.
- Allocation failure follows Rust's normal allocation policy; it is not converted into C's `-1` out-of-memory result. Depth exhaustion does preserve position `-1` and `ErrorKind::DepthLimit`.
- Borrowed cells and callbacks enforce their lifetimes at compile time. A raw pointer-based C ABI is omitted because it would require unsafe pointer operations.

## Unsafe-free proof

The library and every Rust test/example target contain `#![forbid(unsafe_code)]`. There are no normal or development Rust dependencies and no build script. The following audit produces no unsafe blocks:

```sh
grep -RIn --include='*.rs' -E '\bunsafe[[:space:]]*\{' src tests examples
cargo tree --edges normal       # only tinyexpr-rs itself
cargo clippy -j 2 --all-targets -- -D warnings
```

`grep` was used instead of adding cargo-geiger and its dependency/toolchain overhead. The C oracles and benchmark are test-only reference programs and are not linked into the Rust library.

## Benchmarks

Command: `make benchmark ITERATIONS=10000 SAMPLES=7` (the defaults are the same). C uses `cc -O2 -std=c99`; Rust uses `--release` with thin LTO. Both parse/evaluate identical `benches/workload.txt` expressions with the same variable bindings and initial values. Three matched operations are measured:

1. Compile plus free/drop, including optimization.
2. Compile, evaluate once, then free/drop.
3. Compile once outside the loop, then repeatedly evaluate while updating both variables.

Reference environment: Linux x86_64 under gVisor, 2 available CPUs, GCC 16.2.1, rustc 1.100.1, 2026-12-15. Figures are **median wall time per operation from seven samples of 10,000 iterations**, not a cross-platform guarantee. Result checksums match exactly.

| Operation | C | Rust | Relative result |
| --- | ---: | ---: | --- |
| Compile + free/drop | 7.622 µs | 14.378 µs | Rust 1.89× slower |
| Compile + evaluate + free/drop | 8.009 µs | 15.383 µs | Rust 1.92× slower |
| Repeated evaluation | 0.354 µs | 1.145 µs | Rust 3.23× slower |

C wins all three operations. The safe tree, callback abstraction, and iterative work/value stacks cost more than C's compact pointer nodes and direct recursion. Re-run the target for host-specific numbers; raw output is written to ignored `benches/results.txt`.
