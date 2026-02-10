//! Grammar:
//! expr           → assignment
//! assignment     → IDENT "=" assignment  // Right-associative
//!                | additive
//! additive       → multiplicative ( "+" multiplicative )*
//! multiplicative → unary ( "*" unary )*
//! unary         -> primary | "-" unary
//! primary        → NUMBER
//!                | IDENT
//!                | "(" expr ")"

use pratt_parser::repl::{ReplConfig, repl};

fn main() -> anyhow::Result<()> {
    repl(&ReplConfig::default())
}
