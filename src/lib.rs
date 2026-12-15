//! Safe, dependency-free Rust port of tinyexpr v1.1.1.
//!
//! Compiled expressions borrow variables and callbacks, so they can be evaluated
//! repeatedly while captured `Cell` values change. No raw pointers are used.

#![forbid(unsafe_code)]

mod builtin;
mod expr;
mod parser;

pub use builtin::Builtin;
pub use expr::{Binding, Expr, Variable};
pub use parser::{
    CompileOptions, Error, ErrorKind, TE_MAX_DEPTH, compile, compile_bytes,
    compile_bytes_with_options, compile_with_options, interp,
};

/// Upstream release implemented by this crate.
pub const TINYEXPR_VERSION: &str = "1.1.1";
