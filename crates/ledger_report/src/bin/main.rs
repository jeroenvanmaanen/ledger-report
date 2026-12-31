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
        /// The root URL for the Ledger API
        #[arg(short, long)]
        api_root: Option<String>,

        /// Report for one Jar only
        #[arg(short, long)]
        jar: Option<String>,

        /// YYYY or YYYY-MM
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
            jar,
            ..
        } => {
            let ledger_data = prepare_data(api_root.as_deref(), &date_prefix)?;
            report(&ledger_data, jar.as_deref());
        }
    }
    Ok(())
}
