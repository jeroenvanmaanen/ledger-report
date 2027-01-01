use std::env;

use clap::{Parser, Subcommand, ValueEnum};
use ledger_report::{DEFAULT_API_ROOT, details, extract_jar, prepare_data, report};
use log::{debug, info};
use n0_error::AnyError;

use crate::Command::*;

/// Generate reports from ledger data
#[derive(Parser, Debug)]
struct CommandLine {
    /// The root URL for the Ledger API
    #[arg(short, long)]
    api_root: Option<String>,

    #[command(subcommand)]
    command: Command,
}

/// Generate reports from ledger data
#[derive(Subcommand, Debug)]
enum Command {
    /// Generate a report for the given date prefix
    Report {
        /// Report for one Jar only
        #[arg(short, long)]
        jar: Option<String>,

        /// YYYY or YYYY-MM
        date_prefix: String,
    },

    /// Extract all payment entries for a Jar in the given time-frame
    ExtractJar {
        /// Jar to extract for
        jar: String,

        /// YYYY or YYYY-MM
        date_prefix: String,
    },

    Details {
        /// ID type (default: "entry-key")
        #[arg(short, long)]
        id_type: Option<IdType>,

        /// Show related objects
        #[arg(short, long)]
        related: bool,

        id: String,
    },
}

/// ID type
#[derive(ValueEnum, Clone, Copy, Debug)]
enum IdType {
    EntryKey,
    EntryId,
    CompoundId,
}

fn main() {
    if let Err(error) = try_main() {
        eprintln!("{error:#?}");
    }
}

fn try_main() -> Result<(), AnyError> {
    env_logger::init();
    info!("Ledger report\n");

    let command_line = CommandLine::parse_from(env::args());
    debug!("Command line arguments: [{command_line:?}]");

    let api_root = (&command_line.api_root)
        .as_deref()
        .unwrap_or(DEFAULT_API_ROOT);

    match command_line.command {
        Report {
            date_prefix, jar, ..
        } => {
            let ledger_data = prepare_data(&api_root, &date_prefix)?;
            let jar = jar.as_deref().map(str::to_uppercase);
            report(&ledger_data, jar.as_deref());
        }
        ExtractJar {
            jar, date_prefix, ..
        } => {
            let ledger_data = prepare_data(&api_root, &date_prefix)?;
            let jar = jar.to_uppercase();
            extract_jar(&ledger_data, &jar);
        }
        Details {
            id_type,
            id,
            related,
            ..
        } => {
            details(&api_root, &id, into_lib_id_type(id_type), related)?;
        }
    }
    Ok(())
}

fn into_lib_id_type(id_type: Option<IdType>) -> ledger_report::IdType {
    match id_type {
        Some(IdType::EntryKey) => ledger_report::IdType::EntryKey,
        Some(IdType::EntryId) => ledger_report::IdType::EntryId,
        Some(IdType::CompoundId) => ledger_report::IdType::CompoundId,
        None => ledger_report::IdType::EntryKey,
    }
}
