use std::collections::HashMap;

use log::{debug, info};

use crate::{
    details_of_compound,
    ledger_client::get_compound,
    prepare::{CompoundData, Entry, LedgerData, jar_count, jar_label},
    rules::Treatment::{self, Other},
};

pub fn extract_jar(ledger_data: &LedgerData, jar: &str) {
    info!("\n");
    let jar_label = jar_label(jar).unwrap_or(jar.to_owned());
    info!("Extract payment entries for jar: [{jar_label}]");
    let compound_map = &ledger_data.compound_map;
    let first_in_compound = &ledger_data.first_in_compound;
    let compound_entries = &ledger_data.compound_entries;
    let entry_map = &ledger_data.entry_map;
    let mut treatment_map = HashMap::<String, Treatment>::new();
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
            let compound_id = compound_data.compound_id();
            if !belongs_to_jar(jar, entry, compound_data) || jar_count(compound_data) > 1 {
                let jars = list_keys(&compound_data.amounts());
                let key = entry.key();
                let c_id = compound_id;
                debug!("Wrong jar: {key}: [{jars}]: ({c_id})");
                continue;
            }
            let empty = vec![];
            for entry_id in compound_entries.get(compound_id).unwrap_or(&empty) {
                if let Some(entry) = entry_map.get(entry_id) {
                    let treatment = if let Some(t) = treatment_map.get(compound_id) {
                        t.clone()
                    } else {
                        let t = get_compound(compound_id)
                            .ok()
                            .and_then(|compound| details_of_compound(&compound).ok())
                            .map(|details| details.treatment().clone())
                            .unwrap_or(Other);
                        treatment_map.insert(compound_id.clone(), t.clone());
                        t
                    };
                    show_extracted_entry(entry, None, treatment);
                }
            }
        } else {
            show_extracted_entry(entry, Some(jar), Other);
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

fn show_extracted_entry(entry: &Entry, jar: Option<&str>, treatment: Treatment) {
    if entry.is_green()
        && jar.map(|j| entry.jar() == j).unwrap_or(true)
        && entry.contra_jar() == "*"
    {
        let key = entry.key();
        let treatment = format!("{treatment}");
        let formatted = format_amount(*entry.amount_cents());
        let contra_account = entry.contra_account();
        let t_desc = truncate(entry.description(), 30);
        let t_remarks = truncate(entry.remarks(), 105);
        println!(
            "{key:14} {treatment:10} {formatted:>10} {contra_account:22} {t_desc:30} {t_remarks:105}"
        );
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
