# Upstream source

- Project: [codeplea/tinyexpr](https://github.com/codeplea/tinyexpr)
- Release tag: [`v1.1.1`](https://github.com/codeplea/tinyexpr/releases/tag/v1.1.1)
- Annotated tag object: `f5835a6295782d482c8e41b21feaa14615798de8`
- Tagged commit: `6d2233ce14dca063994708a91b3b98e24e8aa0c3`
- Retrieved: 2026-12-15 from `https://github.com/codeplea/tinyexpr/archive/refs/tags/v1.1.1.tar.gz`
- License: zlib; identical copies are retained at crate-root `LICENSE` and `upstream/LICENSE`.

The `upstream/` directory is the unmodified tagged archive with its top-level
directory removed. The core library and upstream smoke suite total 2,064 lines
(`tinyexpr.c`, `tinyexpr.h`, and `smoke.c`), below the 3,000-line selection limit.
The C source is used only for differential tests and fair benchmarks; it is not
linked into the Rust library.
