use std::fs;
use std::path::PathBuf;

use clap::{Parser, Subcommand};
use crustacean_backend_cs::emit_module as emit_cs_module;
use crustacean_backend_go::emit_module as emit_go_module;
use crustacean_backend_java::emit_module as emit_java_module;
use crustacean_backend_js::emit_module as emit_js_module;
use crustacean_backend_py::emit_module as emit_py_module;
use crustacean_backend_ts::emit_module as emit_ts_module;
use crustacean_formatter::format_program;
use crustacean_lexer::lex;
use crustacean_lowering::lower_program;
use crustacean_parser::parse_source;
use crustacean_source::SourceFile;

#[derive(Debug, Parser)]
#[command(name = "crustc")]
#[command(about = "Early Crustacean reference compiler")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    Check { path: PathBuf },
    Lex { path: PathBuf },
    Parse { path: PathBuf },
    Fmt {
        path: PathBuf,
        #[arg(long)]
        write: bool,
        #[arg(long, conflicts_with = "write")]
        check: bool,
    },
    Lower { path: PathBuf },
    EmitCs { path: PathBuf },
    EmitJava { path: PathBuf },
    EmitJs { path: PathBuf },
    EmitPy { path: PathBuf },
    EmitTs { path: PathBuf },
    EmitGo { path: PathBuf },
}

fn main() {
    let cli = Cli::parse();

    if let Err(message) = run(cli.command) {
        eprintln!("{message}");
        std::process::exit(1);
    }
}

fn run(command: Command) -> Result<(), String> {
    match command {
        Command::Check { path } => {
            let source = load_source(&path)?;
            let parsed = parse_source(&source);

            for diagnostic in &parsed.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !parsed.diagnostics.is_empty() {
                return Err(format!(
                    "check failed for {} with {} diagnostic(s)",
                    path.display(),
                    parsed.diagnostics.len()
                ));
            }

            let lowered = lower_program(&parsed.program);
            for diagnostic in &lowered.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !lowered.diagnostics.is_empty() {
                return Err(format!(
                    "type check failed for {} with {} diagnostic(s)",
                    path.display(),
                    lowered.diagnostics.len()
                ));
            }

            println!(
                "ok: module={:?} declarations={} functions={} tokens={}",
                lowered.module.name,
                parsed.program.declarations.len(),
                lowered.module.functions.len(),
                parsed.token_count
            );
            Ok(())
        }
        Command::Lex { path } => {
            let source = load_source(&path)?;
            for token in lex(&source) {
                println!("{token:?}");
            }
            Ok(())
        }
        Command::Parse { path } => {
            let source = load_source(&path)?;
            let result = parse_source(&source);

            for diagnostic in &result.diagnostics {
                eprintln!("{diagnostic}");
            }

            println!("{:#?}", result.program);
            if result.diagnostics.is_empty() {
                Ok(())
            } else {
                Err(format!(
                    "parse completed with {} diagnostic(s)",
                    result.diagnostics.len()
                ))
            }
        }
        Command::Lower { path } => {
            let source = load_source(&path)?;
            let parsed = parse_source(&source);

            for diagnostic in &parsed.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !parsed.diagnostics.is_empty() {
                return Err(format!(
                    "cannot lower {} because parsing failed",
                    path.display()
                ));
            }

            let lowered = lower_program(&parsed.program);
            for diagnostic in &lowered.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !lowered.diagnostics.is_empty() {
                return Err(format!(
                    "lower completed with {} diagnostic(s)",
                    lowered.diagnostics.len()
                ));
            }

            println!("{:#?}", lowered.module);
            Ok(())
        }
        Command::Fmt { path, write, check } => {
            let source = load_source(&path)?;
            let result = parse_source(&source);

            for diagnostic in &result.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !result.diagnostics.is_empty() {
                return Err(String::from("cannot format source until parsing succeeds"));
            }

            let formatted = format_program(&result.program);
            if check {
                if source.text() == formatted {
                    println!("ok: {} is already formatted", path.display());
                    Ok(())
                } else {
                    Err(format!(
                        "format check failed for {}: source is not in canonical format",
                        path.display()
                    ))
                }
            } else if write {
                fs::write(&path, formatted)
                    .map_err(|error| format!("failed to write {}: {error}", path.display()))?;
                Ok(())
            } else {
                print!("{formatted}");
                Ok(())
            }
        }
        Command::EmitCs { path } => {
            let source = load_source(&path)?;
            let parsed = parse_source(&source);

            for diagnostic in &parsed.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !parsed.diagnostics.is_empty() {
                return Err(String::from("cannot emit C# until parsing succeeds"));
            }

            let lowered = lower_program(&parsed.program);
            for diagnostic in &lowered.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !lowered.diagnostics.is_empty() {
                return Err(String::from("cannot emit C# until lowering succeeds"));
            }

            println!("{}", emit_cs_module(&lowered.module));
            Ok(())
        }
        Command::EmitJava { path } => {
            let source = load_source(&path)?;
            let parsed = parse_source(&source);

            for diagnostic in &parsed.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !parsed.diagnostics.is_empty() {
                return Err(String::from("cannot emit Java until parsing succeeds"));
            }

            let lowered = lower_program(&parsed.program);
            for diagnostic in &lowered.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !lowered.diagnostics.is_empty() {
                return Err(String::from("cannot emit Java until lowering succeeds"));
            }

            println!("{}", emit_java_module(&lowered.module));
            Ok(())
        }
        Command::EmitTs { path } => {
            let source = load_source(&path)?;
            let parsed = parse_source(&source);

            for diagnostic in &parsed.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !parsed.diagnostics.is_empty() {
                return Err(String::from("cannot emit TypeScript until parsing succeeds"));
            }

            let lowered = lower_program(&parsed.program);
            for diagnostic in &lowered.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !lowered.diagnostics.is_empty() {
                return Err(String::from("cannot emit TypeScript until lowering succeeds"));
            }

            println!("{}", emit_ts_module(&lowered.module));
            Ok(())
        }
        Command::EmitJs { path } => {
            let source = load_source(&path)?;
            let parsed = parse_source(&source);

            for diagnostic in &parsed.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !parsed.diagnostics.is_empty() {
                return Err(String::from("cannot emit JavaScript until parsing succeeds"));
            }

            let lowered = lower_program(&parsed.program);
            for diagnostic in &lowered.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !lowered.diagnostics.is_empty() {
                return Err(String::from("cannot emit JavaScript until lowering succeeds"));
            }

            println!("{}", emit_js_module(&lowered.module));
            Ok(())
        }
        Command::EmitPy { path } => {
            let source = load_source(&path)?;
            let parsed = parse_source(&source);

            for diagnostic in &parsed.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !parsed.diagnostics.is_empty() {
                return Err(String::from("cannot emit Python until parsing succeeds"));
            }

            let lowered = lower_program(&parsed.program);
            for diagnostic in &lowered.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !lowered.diagnostics.is_empty() {
                return Err(String::from("cannot emit Python until lowering succeeds"));
            }

            println!("{}", emit_py_module(&lowered.module));
            Ok(())
        }
        Command::EmitGo { path } => {
            let source = load_source(&path)?;
            let parsed = parse_source(&source);

            for diagnostic in &parsed.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !parsed.diagnostics.is_empty() {
                return Err(String::from("cannot emit Go until parsing succeeds"));
            }

            let lowered = lower_program(&parsed.program);
            for diagnostic in &lowered.diagnostics {
                eprintln!("{diagnostic}");
            }

            if !lowered.diagnostics.is_empty() {
                return Err(String::from("cannot emit Go until lowering succeeds"));
            }

            println!("{}", emit_go_module(&lowered.module));
            Ok(())
        }
    }
}

fn load_source(path: &PathBuf) -> Result<SourceFile, String> {
    SourceFile::load(path).map_err(|error| format!("failed to read {}: {error}", path.display()))
}
