mod check_test_matrix;
mod generate_schema;
mod matrix_evidence;
mod migration_audit;
mod prepare_sdk;

use crate::common::{Level, diagnostic, with_log};
use std::{
    ffi::{OsStr, OsString},
    process::ExitCode,
};

const USAGE: &str = "Usage: grammers-secret-chat <SUBCOMMAND> [ARGS]
       grammers-secret-chat --help | -h | help
       grammers-secret-chat --version | -V

Subcommands:
  prepare-sdk        Prepare the SDK from a verified source checkout
  generate-schema    Generate or check schema output
  migration-audit    Inspect the archived migration ledger
  check-test-matrix  Check archived Python JUnit evidence
  matrix-evidence    Check Rust test, coverage, or doctest evidence

Run grammers-secret-chat <SUBCOMMAND> --help for command options.";

pub(super) fn run(mut args: impl Iterator<Item = OsString>) -> ExitCode {
    let command = args.next();
    match command.as_deref().and_then(OsStr::to_str) {
        Some("prepare-sdk") => with_log("prepare-sdk", || prepare_sdk::run(args)),
        Some("generate-schema") => with_log("generate-schema", || generate_schema::run(args)),
        Some("migration-audit") => with_log("migration-audit", || migration_audit::run(args)),
        Some("check-test-matrix") => with_log("check-test-matrix", || check_test_matrix::run(args)),
        Some("matrix-evidence") => with_log("matrix-evidence", || run_matrix_evidence(args)),
        Some("--help" | "-h" | "help") => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Some("--version" | "-V") => {
            println!("grammers-secret-chat {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        _ => {
            let error = if command.is_none() {
                "Missing subcommand"
            } else {
                "Unknown subcommand"
            };
            eprintln!("{error}. Usage: grammers-secret-chat <SUBCOMMAND> [ARGS]. See --help.");
            ExitCode::from(2)
        }
    }
}

fn run_matrix_evidence(args: impl Iterator<Item = OsString>) -> ExitCode {
    let args = args.collect::<Vec<_>>();
    if let [flag] = args.as_slice() {
        match flag.to_str().unwrap_or_default() {
            "--help" | "-h" => {
                println!("{}", matrix_evidence::USAGE);
                return ExitCode::SUCCESS;
            }
            "--version" | "-V" => {
                println!(
                    "grammers-secret-chat matrix-evidence {}",
                    env!("CARGO_PKG_VERSION")
                );
                return ExitCode::SUCCESS;
            }
            _ => {}
        }
    }
    match matrix_evidence::run(args) {
        Ok(summary) => {
            diagnostic(Level::Info, summary, "Rust evidence checks passed");
            ExitCode::SUCCESS
        }
        Err(error) => {
            diagnostic(
                Level::Error,
                format_args!("Rust matrix evidence rejected: {error}"),
                "Rust matrix evidence rejected",
            );
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::run;
    use std::{ffi::OsString, process::ExitCode};

    #[test]
    fn top_level_options_and_usage_errors_have_distinct_exit_codes() {
        for option in ["--help", "-h", "help", "--version", "-V"] {
            assert_eq!(
                run(std::iter::once(OsString::from(option))),
                ExitCode::SUCCESS
            );
        }
        let usage_error = ExitCode::from(2);
        assert_eq!(run(std::iter::empty()), usage_error);
        assert_eq!(run(std::iter::once(OsString::from("unknown"))), usage_error);
    }
}
