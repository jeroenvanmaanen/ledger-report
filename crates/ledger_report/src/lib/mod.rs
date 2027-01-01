use std::collections::HashMap;

use log::{debug, info};
use n0_error::stack_error;

mod prepare;
mod report;

pub use prepare::prepare_data;
pub use report::report;

use prepare::{CompoundData, Entry, LedgerData, jar_count};

pub fn extract_jar(ledger_data: &LedgerData, jar: &str) {
    info!("\n");
    info!("Extract payment entries");
    let compound_map = &ledger_data.compound_map;
    let first_in_compound = &ledger_data.first_in_compound;
    let compound_entries = &ledger_data.compound_entries;
    let entry_map = &ledger_data.entry_map;
    for entry in &ledger_data.raw_entries {
        debug!("Entry: {}", entry.key());
        if entry.is_hidden() {
            debug!("Hidden: {}", entry.key());
            continue;
        }
        if entry.compound_id().is_some() && !first_in_compound.contains(entry.id()) {
            debug!("Trailing: {}", entry.key());
            continue;
        }
        if let Some(compound_data) = entry
            .compound_id()
            .as_ref()
            .and_then(|c| compound_map.get(c))
        {
            if !belongs_to_jar(jar, entry, compound_data) || jar_count(compound_data) > 1 {
                let jars = list_keys(&compound_data.amounts());
                let key = entry.key();
                let c_id = compound_data.compound_id();
                debug!("Wrong jar: {key}: [{jars}]: ({c_id})");
                continue;
            }
            let empty = vec![];
            for entry_id in compound_entries
                .get(compound_data.compound_id())
                .unwrap_or(&empty)
            {
                if let Some(entry) = entry_map.get(entry_id) {
                    show_extracted_entry(entry, None);
                }
            }
        } else {
            show_extracted_entry(entry, Some(jar));
        }
    }
}

fn belongs_to_jar(jar: &str, entry: &Entry, compound_data: &CompoundData) -> bool {
    entry.intended_jar() == jar
        || compound_data
            .amounts()
            .get(jar)
            .map(|a| *a != 0)
            .unwrap_or(false)
}

fn show_extracted_entry(entry: &Entry, jar: Option<&str>) {
    if entry.is_green()
        && jar.map(|j| entry.jar() == j).unwrap_or(true)
        && entry.contra_jar() == "*"
    {
        let key = entry.key();
        let formatted = format_amount(*entry.amount_cents());
        let contra_account = entry.contra_account();
        let t_desc = truncate(entry.description(), 20);
        let t_remarks = truncate(entry.remarks(), 85);
        info!("{key:14} {formatted:>10} {contra_account:22} {t_desc:20} {t_remarks:85}");
    } else {
        let entry_jar = entry.jar();
        let contra_jar = entry.contra_jar();
        debug!("Wrong jars: [{jar:?}] [{entry_jar}] [{contra_jar}]");
    }
}

fn truncate(s: &str, max_chars: usize) -> &str {
    match s.char_indices().nth(max_chars) {
        None => s,
        Some((i, _)) => &s[..i],
    }
}

fn format_amount(amount: i32) -> String {
    let abs = amount.abs();
    let sign = if amount < 0 { "-" } else { "" };
    let units = abs / 100;
    let cents = abs % 100;
    format!("{sign}{units},{cents:02}")
}

fn list_keys<V>(map: &HashMap<String, V>) -> String {
    let keys = map.keys().map(|s| s.as_ref()).collect::<Vec<&str>>();
    keys.join(" ")
}

#[stack_error(derive, add_meta, std_sources)]
enum ReportError {
    RuntimeError { message: String },
    HttpError { source: reqwest::Error },
    JsonError { source: serde_json::Error },
}
