use clap::Parser;

fn main() {
    let cli = pdf_to_image::Cli::parse();
    if let Err(error) = pdf_to_image::run(cli) {
        eprintln!("Error: {error}");
        std::process::exit(1);
    }
}
