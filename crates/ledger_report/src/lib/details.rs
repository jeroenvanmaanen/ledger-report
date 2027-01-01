use log::{debug, warn};
use n0_error::e;
use serde::Serialize;

use crate::{
    errors::ReportError::{self, JsonError},
    ledger_client::{get_compound, get_entries, get_entry},
    prepare::{Compound, Entry},
};

#[derive(Debug)]
pub enum IdType {
    EntryKey,
    EntryId,
    CompoundId,
}

pub fn details(
    api_root: &str,
    id: &str,
    id_type: IdType,
    related: bool,
) -> Result<(), ReportError> {
    debug!("Get details for entry: [{id}] ({:?})", id_type);
    match id_type {
        IdType::EntryKey => {
            let date = if let Some(pos) = id.find("_") {
                &id[..pos]
            } else {
                id
            };
            let entries = get_entries(api_root, date)?;
            for entry in entries {
                if entry.key() == id {
                    details_of_entry(api_root, &entry, related)?;
                    break;
                }
            }
        }
        IdType::EntryId => {
            let entry = get_entry(api_root, id)?;
            details_of_entry(api_root, &entry, related)?;
        }
        IdType::CompoundId => {
            let compound = get_compound(api_root, id)?;
            details_of_compound(api_root, &compound, related)?;
        }
    };
    Ok(())
}

fn details_of_entry(api_root: &str, entry: &Entry, related: bool) -> Result<(), ReportError> {
    if let Some(compound_id) = entry.compound_id()
        && related
    {
        if let Err(e) = details(api_root, compound_id, IdType::CompoundId, true) {
            warn!("Error while showing details of [{compound_id}]: [{e}]");
        } else {
            return Ok(());
        }
    }
    print_as_json(entry)
}

fn details_of_compound(
    api_root: &str,
    compound: &Compound,
    related: bool,
) -> Result<(), ReportError> {
    print_as_json(compound)?;
    if !related {
        return Ok(());
    }
    for member in compound.members().values() {
        let entry_id = member.id();
        details(api_root, entry_id, IdType::EntryId, false)?;
    }
    Ok(())
}

fn print_as_json<S: Serialize>(serializable: &S) -> Result<(), ReportError> {
    let pretty =
        serde_json::to_string_pretty(&serializable).map_err(|source| e!(JsonError { source }))?;
    println!("{pretty}");
    Ok(())
}
