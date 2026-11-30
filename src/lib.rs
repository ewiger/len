//! LEN, a declarative language for reasoning about knowledge.
//!
//! The library behind the `len` command, one module for each stage a program
//! goes through:
//!
//! - [`syntax`]: the lexer, the parser and the syntax tree.
//! - [`core`]: the elaborated program and the backend interface.
//! - [`elaborator`]: modules, name resolution and type checks.
//! - [`extension`]: packages implementing module declarations natively.
//! - [`horn`]: the built-in Horn-clause backend.
//! - [`lean`]: the backend that checks Lean proofs of translated claims.
//! - [`state`]: the artifact store and the project state.
//! - [`sync`]: the records, stamps and manifests written into a knowledge
//!   base.

pub mod core;
pub mod elaborator;
pub mod extension;
pub mod horn;
pub mod lean;
pub mod library;
pub mod objects;
pub mod state;
pub mod sync;
pub mod syntax;
