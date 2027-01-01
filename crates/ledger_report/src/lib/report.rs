use log::info;

use crate::prepare::{CompoundData, Entry, LedgerData, jar_count};

pub fn report(ledger_data: &LedgerData, jar: Option<&str>) {
    let compound_map = &ledger_data.compound_map;
    let first_in_compound = &ledger_data.first_in_compound;
    for entry in &ledger_data.raw_entries {
        if entry.is_hidden() {
            continue;
        }
        if entry.compound_id().is_some() && !first_in_compound.contains(entry.id()) {
            continue;
        }
        if let Some(compound_data) = entry
            .compound_id()
            .as_ref()
            .and_then(|c| compound_map.get(c))
        {
            if let Some(j) = jar
                && !compound_data.amounts().contains_key(j)
            {
                continue;
            }
            if jar_count(compound_data) > 1 {
                show_complex_compound(entry, compound_data);
            } else {
                show_simple_compound(entry, compound_data);
            }
        } else {
            if let Some(j) = jar
                && entry.jar() != j
                && entry.contra_jar() != j
            {
                continue;
            }
            show_entry(entry);
        }
    }
}

fn show_complex_compound(entry: &Entry, compound_data: &CompoundData) {
    let color = if entry.is_green() { "green" } else { "red" };
    let c_id = entry.compound_id().as_deref().unwrap_or_default();
    let c_type = compound_data.compound_type();
    info!("{:14} ({color:5}) ({:?} {}) [", entry.key(), c_type, c_id);
    for (jar, data) in compound_data.amounts() {
        if *data != 0 {
            info!("  {jar}: {data} ({})", c_id);
        }
    }
    info!("]");
}
fn show_simple_compound(entry: &Entry, compound_data: &CompoundData) {
    let color = if entry.is_green() { "green" } else { "red" };
    let key = entry.key();
    let c_id = compound_data.compound_id();
    let c_type = compound_data.compound_type();
    for (jar, data) in compound_data.amounts() {
        if *data != 0 && jar != "*" {
            let (arrow, amount) = as_arrow(*entry.amount_cents());
            info!("{key:14} ({color:5}) {jar} {arrow} {amount} {arrow} * ({c_type:?} {c_id})");
            break;
        }
    }
}

fn show_entry(entry: &Entry) {
    let color = if entry.is_green() { "green" } else { "red" };
    let key = entry.key();
    let jar = entry.jar();
    let contra_jar = entry.contra_jar();
    let (arrow, amount) = as_arrow(*entry.amount_cents());
    info!("{key:14} ({color:5}) {jar} {arrow} {amount} {arrow} {contra_jar}");
}

fn as_arrow(amount: i32) -> (&'static str, u32) {
    if amount > 0 {
        ("<-", amount as u32)
    } else {
        ("->", -amount as u32)
    }
}
