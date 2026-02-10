use std::io::Write as _;

use color_print::{cprintln, cstr};

use crate::{native::NativeFunctionBuilder, parser::Parser, runtime::RuntimeBuilder, token::Tokenizer, value::Value};

/// prints the text and flushes the stdout
fn printflush(text: &str) {
    print!("{text}");
    let _ = std::io::stdout().flush();
}



/// Runs the REPL
pub fn repl(config: &ReplConfig) -> anyhow::Result<()> {
    let mut input_buf = String::new();
    let mut runtime = RuntimeBuilder::new()
        .define_native(
            NativeFunctionBuilder::new("print", 1, |args| {
                let v = &args[0];
                println!("{}", v);
                Ok(Value::Unit)
            })
        )
        .build();
    loop {
        printflush(cstr!("<green>expression #</> "));
        input_buf.clear();
        std::io::stdin().read_line(&mut input_buf)?;
        if input_buf.starts_with(".exit") {
            break;
        }
        let tokenizer = Tokenizer::new(input_buf.clone());
        match tokenizer.tokenize() {
            Ok(tokens) => {
                // for tok in tokens.iter() {
                //     print!("\"{}\",", tok);
                // }
                // println!();
                match Parser::new(tokens, runtime.get_constant_table_mut()).parse() {
                    Ok(parsed) => {
                        if config.debug_ast {
                            println!("Debug = {}", parsed);
                        }
                        match runtime.eval(parsed) {
                            Ok(r) => {
                                if config.debug_env {
                                    println!("env debug begin");
                                    runtime.debug_env();
                                    println!("env debug end");
                                }
                                if config.debug_constant_table {
                                    runtime.debug_constant_table();
                                }
                                cprintln!("<blue>-----------------------------------</>");
                                println!("{}", r);
                            }
                            Err(e) => {
                                cprintln!("<red>RuntimeError:</> {:?}", e);
                            }
                        };
                    }
                    Err(e) => {
                        println!("{:?}", e);
                    }
                }
            }
            Err(e) => {
                println!("{:?}", e);
            }
        }
    }

    Ok(())
}

pub struct ReplConfig {
    pub debug_ast: bool,
    pub debug_env: bool,
    pub debug_constant_table : bool,
}
impl Default for ReplConfig {
    fn default() -> Self {
        Self {
            debug_ast: true,
            debug_env: true,
            debug_constant_table : true,
        }
    }
}
