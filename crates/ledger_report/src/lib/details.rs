use std::collections::HashMap;

use derive_getters::Getters;
use log::{debug, warn};
use n0_error::e;
use serde::Serialize;

use crate::{
    errors::ReportError::{self, JsonError},
    ledger_client::{get_compound, get_entries, get_entry},
    prepare::{Compound, Entry},
    rules::{
        Treatment::{self, Other},
        apply_rules,
    },
};

#[derive(Debug)]
pub enum IdType {
    EntryKey,
    EntryId,
    CompoundId,
}

#[derive(Serialize, Getters, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Details {
    compound: Compound,
    entries: HashMap<String, Entry>,
    treatment: Treatment,
}

pub fn details(id: &str, id_type: IdType, related: bool) -> Result<(), ReportError> {
    debug!("Get details for entry: [{id}] ({:?})", id_type);
    match id_type {
        IdType::EntryKey => {
            let date = if let Some(pos) = id.find("_") {
                &id[..pos]
            } else {
                id
            };
            let entries = get_entries(date)?;
            for entry in entries {
                if entry.key() == id {
                    show_details_of_entry(&entry, related)?;
                    break;
                }
            }
        }
        IdType::EntryId => {
            let entry = get_entry(id)?;
            show_details_of_entry(&entry, related)?;
        }
        IdType::CompoundId => {
            let compound = get_compound(id)?;
            show_details_of_compound(&compound, related)?;
        }
    };
    Ok(())
}

fn show_details_of_entry(entry: &Entry, related: bool) -> Result<(), ReportError> {
    if let Some(compound_id) = entry.compound_id()
        && related
    {
        if let Err(e) = details(compound_id, IdType::CompoundId, true) {
            warn!("Error while showing details of [{compound_id}]: [{e}]");
        } else {
            return Ok(());
        }
    }
    print_as_json(entry)
}

fn show_details_of_compound(compound: &Compound, related: bool) -> Result<(), ReportError> {
    if related {
        match details_of_compound(compound) {
            Ok(details) => {
                if let Err(e) = print_as_json(&details) {
                    warn!(
                        "Error serializing details of compound: [{}]: [{e}]",
                        compound.id()
                    );
                } else {
                    return Ok(());
                }
            }
            Err(e) => warn!(
                "Error fetching details of compound: [{}]: [{e}]",
                compound.id()
            ),
        }
    }
    print_as_json(compound)
}

fn print_as_json<S: Serialize>(serializable: &S) -> Result<(), ReportError> {
    let pretty =
        serde_json::to_string_pretty(&serializable).map_err(|source| e!(JsonError { source }))?;
    println!("{pretty}");
    Ok(())
}

pub fn details_of_compound(compound: &Compound) -> Result<Details, ReportError> {
    debug!("Load details of compound: [{}]", compound.id());
    let compound = compound.clone();
    let mut entries = HashMap::new();
    for member in compound.members().values() {
        let entry_id = member.id();
        let entry = get_entry(entry_id)?;
        entries.insert(entry_id.to_owned(), entry);
    }
    let mut compound_details = Details {
        compound,
        entries,
        treatment: Other,
    };
    let treatment = apply_rules(&compound_details)?;
    compound_details.treatment = treatment;
    Ok(compound_details)
}
