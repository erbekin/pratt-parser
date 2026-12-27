use std::{
    fs,
    io::stdout,
    path::Path,
};

use anyhow::Context;

use crate::{
    parser::Parser,
    repl::{ReplConfig, build_runtime},
    runtime::Runtime,
    token::Tokenizer,
    value::Value,
};

pub fn run_source(source: String, config: &ReplConfig) -> anyhow::Result<(Value, Runtime)> {
    let mut runtime = build_runtime();
    let tokens = Tokenizer::new(source).tokenize()?;
    let program = Parser::new(tokens, runtime.get_constant_table_mut()).parse_program()?;

    let mut last_val = Value::Unit;
    for expr in program {
        if config.debug_ast {
            println!("Debug = {}", expr);
        }
        last_val = runtime.eval(expr)?;
    }

    if config.debug_env {
        println!("env debug begin");
        runtime.debug_env();
        println!("env debug end");
    }
    if config.debug_constant_table {
        runtime.debug_constant_table();
    }

    Ok((last_val, runtime))
}

pub fn run_file(path: &Path, config: &ReplConfig) -> anyhow::Result<Value> {
    let source = fs::read_to_string(path)
        .with_context(|| format!("failed to read source file '{}'", path.display()))?;
    let (val, runtime) = run_source(source, config)?;
    if !matches!(val, Value::Unit) {
        runtime.display_value(&mut stdout(), &val)?;
        println!();
    }
    Ok(val)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quiet_config() -> ReplConfig {
        ReplConfig {
            debug_ast: false,
            debug_env: false,
            debug_constant_table: false,
        }
    }

    #[test]
    fn run_source_multiline_with_comments_and_functions() {
        let src = r#"
// Define a helper function
let square(n) = n * n;

let total = while i < 4 using { let i = 0; let s = 0; s } do {
    i = i + 1;
    s = s + square(i);
    s
}

// Final expression is returned
total
"#;
        let (val, _) = run_source(src.to_owned(), &quiet_config()).unwrap();
        assert!(matches!(val, Value::Int(30)));
    }

    #[test]
    fn run_source_empty_or_comments_returns_unit() {
        let (empty_val, _) = run_source("".to_owned(), &quiet_config()).unwrap();
        assert!(matches!(empty_val, Value::Unit));

        let (comment_val, _) = run_source("// just a comment\n  // another".to_owned(), &quiet_config()).unwrap();
        assert!(matches!(comment_val, Value::Unit));
    }

    #[test]
    fn run_file_executes_temp_file() {
        let temp_path = std::env::temp_dir().join(format!(
            "pratt_parser_runner_test_{}.pratt",
            std::process::id()
        ));
        fs::write(&temp_path, "// temp program\nlet x = 20\nx + 22\n").unwrap();
        let res = run_file(&temp_path, &quiet_config());
        let _ = fs::remove_file(&temp_path);
        let val = res.unwrap();
        assert!(matches!(val, Value::Int(42)));
    }

    #[test]
    fn run_file_missing_returns_err() {
        let missing = std::env::temp_dir().join("pratt_parser_definitely_missing_12345.pratt");
        assert!(run_file(&missing, &quiet_config()).is_err());
    }
}
