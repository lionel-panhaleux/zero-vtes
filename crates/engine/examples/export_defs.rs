//! Generate or check `data/defs.json` and `data/defs.schema.json`:
//!   cargo run -p zero-vtes-engine --features export --profile ci --example export_defs -- --write
//!   cargo run -p zero-vtes-engine --features export --profile ci --example export_defs -- --check

use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut mode = "write";
    let mut defs_path = PathBuf::from("data/defs.json");
    let mut schema_path = PathBuf::from("data/defs.schema.json");

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--write" => mode = "write",
            "--check" => mode = "check",
            "defs" => mode = "stdout_defs",
            "schema" => mode = "stdout_schema",
            "--defs" => {
                let Some(p) = args.next() else {
                    eprintln!("--defs requires a path");
                    return ExitCode::FAILURE;
                };
                defs_path = PathBuf::from(p);
            }
            "--schema" => {
                let Some(p) = args.next() else {
                    eprintln!("--schema requires a path");
                    return ExitCode::FAILURE;
                };
                schema_path = PathBuf::from(p);
            }
            other => {
                eprintln!(
                    "unknown argument {other:?}; usage: export_defs [--write|--check|defs|schema] [--defs PATH] [--schema PATH]"
                );
                return ExitCode::FAILURE;
            }
        }
    }

    match mode {
        "stdout_defs" => {
            print!("{}", zvtes::export::defs_json());
            ExitCode::SUCCESS
        }
        "stdout_schema" => {
            print!("{}", zvtes::export::schema_json());
            ExitCode::SUCCESS
        }
        "write" => {
            let defs = zvtes::export::defs_json();
            let schema = zvtes::export::schema_json();
            if let Some(parent) = defs_path.parent().filter(|p| !p.as_os_str().is_empty()) {
                fs::create_dir_all(parent).expect("create defs parent dir");
            }
            if let Some(parent) = schema_path.parent().filter(|p| !p.as_os_str().is_empty()) {
                fs::create_dir_all(parent).expect("create schema parent dir");
            }
            fs::write(&defs_path, &defs).expect("write defs.json");
            fs::write(&schema_path, &schema).expect("write defs.schema.json");
            eprintln!(
                "wrote {} ({} bytes) and {} ({} bytes)",
                defs_path.display(),
                defs.len(),
                schema_path.display(),
                schema.len()
            );
            ExitCode::SUCCESS
        }
        "check" => {
            let expected_defs = zvtes::export::defs_json();
            let expected_schema = zvtes::export::schema_json();
            let mut ok = true;
            for (path, expected) in [
                (&defs_path, &expected_defs),
                (&schema_path, &expected_schema),
            ] {
                match fs::read_to_string(path) {
                    Ok(actual) if actual == *expected => {}
                    Ok(_) => {
                        eprintln!(
                            "{} is stale; regenerate with:\n  cargo run -p zero-vtes-engine --features export --profile ci --example export_defs -- --write",
                            path.display()
                        );
                        ok = false;
                    }
                    Err(e) => {
                        eprintln!("cannot read {}: {e}", path.display());
                        ok = false;
                    }
                }
            }
            if ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        _ => unreachable!(),
    }
}
