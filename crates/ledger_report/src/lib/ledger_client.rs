use std::sync::{LazyLock, RwLock};

use chashmap::CHashMap;
use log::{debug, warn};
use n0_error::e;
use reqwest::blocking as reqwest_b;

use crate::errors::ReportError;
use crate::errors::ReportError::*;
use crate::prepare::{Account, Compound, Entry};

const DEFAULT_API_ROOT: &str = "http://ledger.local.sollunae.net:30021/api/";

static API_ROOT: RwLock<LazyLock<String>> =
    RwLock::new(LazyLock::new(|| DEFAULT_API_ROOT.to_owned()));

static ENTRY_CACHE: LazyLock<CHashMap<String, Entry>> = LazyLock::new(|| CHashMap::new());
static COMPOUND_CACHE: LazyLock<CHashMap<String, Compound>> = LazyLock::new(|| CHashMap::new());

pub fn update_api_root(api_root: Option<&str>) {
    if let Some(api_root) = api_root {
        if let Ok(mut global_api_root) = API_ROOT.write() {
            global_api_root.clear();
            global_api_root.push_str(api_root);
        }
    }
}

fn api_root() -> String {
    if let Ok(guard) = API_ROOT.read() {
        guard.clone()
    } else {
        DEFAULT_API_ROOT.to_owned()
    }
}

pub fn get_accounts() -> Result<Vec<Account>, ReportError> {
    let mut url = api_root();
    url.push_str("accounts");
    debug!("Accounts URL: [{url}]");
    let response = reqwest_b::get(url).map_err(|source| e!(HttpError { source }))?;
    serde_json::from_reader(response).map_err(|source| e!(JsonError { source }))
}

pub fn get_entries(date_prefix: &str) -> Result<Vec<Entry>, ReportError> {
    let mut url = api_root();
    url.push_str("entries/date-prefix?datePrefix=");
    url.push_str(date_prefix);
    debug!("EntriesURL: [{url}]");
    let client = reqwest_b::Client::new();
    let response = client
        .post(url)
        .send()
        .map_err(|source| e!(HttpError { source }))?;
    let entries: Vec<Entry> =
        serde_json::from_reader(response).map_err(|source| e!(JsonError { source }))?;
    for entry in &entries {
        ENTRY_CACHE.insert(entry.id().clone(), entry.clone());
    }
    Ok(entries)
}

pub fn get_entry(entry_id: &str) -> Result<Entry, ReportError> {
    if let Some(entry) = ENTRY_CACHE.get(entry_id) {
        return Ok(entry.clone());
    }
    let mut url = api_root();
    url.push_str("entry/");
    url.push_str(entry_id);
    debug!("Entry URL: [{url}]");
    let response = reqwest_b::get(url).map_err(|source| e!(HttpError { source }))?;
    if !response.status().is_success() {
        return Err(e!(HttpFailedError {
            status: response.status()
        }));
    }
    let response_text = response.text().map_err(|source| e!(HttpError { source }))?;
    let entry: Entry =
        match serde_json::from_str(&response_text).map_err(|source| e!(JsonError { source })) {
            Ok(c) => c,
            Err(e) => {
                warn!("Could not parse JSON: [{}]", &response_text);
                return Err(e);
            }
        };
    ENTRY_CACHE.insert(entry.id().clone(), entry.clone());
    Ok(entry)
}

pub fn get_compound(compound_id: &str) -> Result<Compound, ReportError> {
    if let Some(compound) = COMPOUND_CACHE.get(compound_id) {
        return Ok(compound.clone());
    }
    let mut url = api_root();
    url.push_str("compound/");
    url.push_str(compound_id);
    debug!("Compound URL: [{url}]");
    let response = reqwest_b::get(url).map_err(|source| e!(HttpError { source }))?;
    if !response.status().is_success() {
        return Err(e!(HttpFailedError {
            status: response.status()
        }));
    }
    let response_text = response.text().map_err(|source| e!(HttpError { source }))?;
    let compound: Compound =
        match serde_json::from_str(&response_text).map_err(|source| e!(JsonError { source })) {
            Ok(c) => c,
            Err(e) => {
                warn!("Could not parse JSON: [{}]", &response_text);
                return Err(e);
            }
        };
    COMPOUND_CACHE.insert(compound_id.to_owned(), compound.clone());
    Ok(compound)
}
