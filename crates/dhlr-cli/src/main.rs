use std::process::ExitCode;

use clap::Parser;
use dhlr_cli::{AppError, Cli, run};

fn main() -> ExitCode {
    let cli = Cli::parse();
    let json = cli.json;
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            if json {
                let cancelled = matches!(error, AppError::Cancelled);
                println!(
                    "{}",
                    serde_json::json!({
                        "type": "error",
                        "message": error.to_string(),
                        "cancelled": cancelled,
                    })
                );
            }
            eprintln!("Error: {error}");
            if matches!(error, AppError::Cancelled) {
                ExitCode::from(130)
            } else {
                ExitCode::FAILURE
            }
        }
    }
}
