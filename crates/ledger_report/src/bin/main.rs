use std::env;

use clap::Parser;
use ledger_report::{prepare_data, report};
use log::info;
use n0_error::AnyError;

use crate::Command::Report;

/// Generate reports from ledger data
#[derive(Parser, Debug)]
enum Command {
    /// Generate a report for the given date prefix
    Report {
        #[arg(short, long)]
        api_root: Option<String>,

        date_prefix: String,
    },
}

fn main() {
    if let Err(error) = try_main() {
        eprintln!("{error:#?}");
    }
}

fn try_main() -> Result<(), AnyError> {
    env_logger::init();
    info!("Ledger report\n");

    let command = Command::parse_from(env::args());
    info!("Command: [{command:?}]");

    match command {
        Report {
            api_root,
            date_prefix,
            ..
        } => {
            let ledger_data = prepare_data(api_root.as_deref(), &date_prefix)?;
            report(&ledger_data);
        }
    }
    Ok(())
}
