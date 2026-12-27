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

use clap::ArgAction;
use pratt_parser::repl::{ReplConfig, repl};

// Basic CLI for config

fn cli() -> ReplConfig {
    let cmd = clap::Command::new("pratt-parser")
    .arg(
        clap::Arg::new("debug-ast")
        .long("debug-ast")
        .alias("da")
        .action(ArgAction::SetTrue)
    )
    .arg(
        clap::Arg::new("debug-constant-table")
        .long("debug-constant-table")
        .alias("dct")
        .action(ArgAction::SetTrue)
    )
    .arg(
        clap::Arg::new("debug-env")
        .long("debug-env")
        .alias("de")
        .action(ArgAction::SetTrue)
    ).get_matches();
    ReplConfig { debug_ast: cmd.get_flag("debug-ast"), debug_env: cmd.get_flag("debug-env"), debug_constant_table: cmd.get_flag("debug-constant-table") }
}

fn main() -> anyhow::Result<()> {
    repl(&ReplConfig {
        ..cli()
    })
}
