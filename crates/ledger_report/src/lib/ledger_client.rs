use log::{debug, warn};
use n0_error::e;
use reqwest::blocking as reqwest_b;

use crate::errors::ReportError;
use crate::errors::ReportError::*;
use crate::prepare::{Account, Compound, Entry};

pub fn get_accounts(api_root: &str) -> Result<Vec<Account>, ReportError> {
    let mut url = api_root.to_string();
    url.push_str("accounts");
    debug!("Accounts URL: [{url}]");
    let response = reqwest_b::get(url).map_err(|source| e!(HttpError { source }))?;
    serde_json::from_reader(response).map_err(|source| e!(JsonError { source }))
}

pub fn get_entries(api_root: &str, date_prefix: &str) -> Result<Vec<Entry>, ReportError> {
    let mut url = api_root.to_string();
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
    Ok(entries)
}

pub fn get_compound(api_root: &str, compound_id: &str) -> Result<Compound, ReportError> {
    let mut url = api_root.to_string();
    url.push_str("compound/");
    url.push_str(compound_id);
    debug!("Compound URL: [{url}]");
    let response = reqwest_b::get(url)
        .map_err(|source| e!(HttpError { source }))?
        .text()
        .map_err(|source| e!(HttpError { source }))?;
    let compound: Compound =
        match serde_json::from_str(&response).map_err(|source| e!(JsonError { source })) {
            Ok(c) => c,
            Err(e) => {
                warn!("Could not parse JSON: [{}]", &response);
                return Err(e);
            }
        };
    Ok(compound)
}
