use clap::Parser;

use monobox::adapters::{engine, tui};
use monobox::pkg::logging;

#[derive(Parser, Debug)]
#[command(
    name = "monobox",
    about = "Terminal UI for Docker and Podman containers",
    disable_version_flag = true
)]
struct Cli {
    /// Show version information
    #[arg(short = 'V', long = "version", alias = "v")]
    version: bool,
}

#[tokio::main]
async fn main() {
    logging::init();

    // Support legacy Go-style `-version` flag as well as `--version` / `-V`
    let raw_args: Vec<String> = std::env::args().collect();
    if raw_args.iter().any(|a| a == "-version") {
        println!("monobox {}", env!("CARGO_PKG_VERSION"));
        return;
    }

    let cli = Cli::parse();
    if cli.version {
        println!("monobox {}", env!("CARGO_PKG_VERSION"));
        return;
    }

    let (provider, engine_name) = match engine::detect_engine().await {
        Ok((p, name)) => (Some(p), name),
        Err(err) => {
            logging::warn(&format!("no container engine detected on startup: {err}"));
            (None, String::new())
        }
    };

    if let Err(err) = tui::run(provider, engine_name).await {
        logging::error(&format!("program exited with error: {err}"));
        eprintln!("monobox: {err}");
        std::process::exit(1);
    }

    logging::info("program exited normally");
}
