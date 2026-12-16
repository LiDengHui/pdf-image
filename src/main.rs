use std::process::ExitCode;

use clap::Parser;

fn main() -> ExitCode {
    let cli = pdf_to_image::Cli::parse();
    match pdf_to_image::run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Error: {error}");
            if matches!(error, pdf_to_image::AppError::Cancelled) {
                ExitCode::from(130)
            } else {
                ExitCode::FAILURE
            }
        }
    }
}
