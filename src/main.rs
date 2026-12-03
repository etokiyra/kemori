use std::process::ExitCode;

use kemori::app::App;
use kemori::cli::{self, Action};
use kemori::self_update;

fn main() -> ExitCode {
    match cli::parse(std::env::args().skip(1)) {
        Ok(Action::Help) => {
            print!("{}", cli::help());
            ExitCode::SUCCESS
        }
        Ok(Action::Version) => {
            println!("{}", cli::version());
            ExitCode::SUCCESS
        }
        Ok(Action::SelfUpdate) => match self_update::run() {
            Ok(report) if report.updated => {
                println!(
                    "Updated kemori {} -> {} at {}",
                    report.current,
                    report.latest,
                    report.path.display()
                );
                ExitCode::SUCCESS
            }
            Ok(report) => {
                println!("kemori {} is up to date", report.current);
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("kemori self-update: {err}");
                ExitCode::FAILURE
            }
        },
        Ok(Action::Run(cli)) => match App::start_cli(cli) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("kemori: {err}");
                ExitCode::FAILURE
            }
        },
        Err(err) => {
            eprintln!("kemori: {err}");
            eprintln!("Try `kemori --help` for usage.");
            ExitCode::FAILURE
        }
    }
}
