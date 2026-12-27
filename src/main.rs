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

use std::path::PathBuf;

use clap::ArgAction;
use pratt_parser::{
    repl::{ReplConfig, repl},
    runner::run_file,
};

// Basic CLI for config

fn cli() -> (Option<PathBuf>, ReplConfig) {
    let cmd = clap::Command::new("pratt-parser")
    .arg(
        clap::Arg::new("file")
        .value_parser(clap::value_parser!(PathBuf))
        .help("Optional source file to execute")
    )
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
    let file = cmd.get_one::<PathBuf>("file").cloned();
    let config = ReplConfig {
        debug_ast: cmd.get_flag("debug-ast"),
        debug_env: cmd.get_flag("debug-env"),
        debug_constant_table: cmd.get_flag("debug-constant-table"),
    };
    (file, config)
}

fn main() -> anyhow::Result<()> {
    let (file, config) = cli();
    if let Some(path) = file {
        run_file(&path, &config)?;
        Ok(())
    } else {
        repl(&config)
    }
}
