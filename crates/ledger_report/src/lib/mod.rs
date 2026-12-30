use log::{debug, info};
use n0_error::{AnyError, e, stack_error};
use reqwest::blocking as reqwest_b;
use serde::{Deserialize, Serialize};

const DEFAULT_API_ROOT: &str = "http://ledger.local.sollunae.net:30021/api/";

use ReportError::*;

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
struct Entry {
    account: String,
    amount: String,
    amount_cents: i32,
    balance_matches_intention: bool,
    code: String,
    compound_id: Option<String>,
    contra_account: String,
    contra_jar: String,
    date: String,
    #[serde(rename = "debetCredit")]
    debit_credit: String,
    description: String,
    hidden: bool,
    id: String,
    intended_jar: String,
    jar: String,
    key: String,
    kind: String,
    remarks: String,
}

pub fn report(api_root: Option<&str>, date_prefix: &str) -> Result<(), AnyError> {
    let api_root = api_root.unwrap_or(DEFAULT_API_ROOT);
    info!("Generate report: [{date_prefix}]: [{api_root}]");

    for entry in get_entries(api_root, date_prefix)? {
        info!("Entry: {entry:?}");
    }

    Ok(())
}

fn get_entries(api_root: &str, date_prefix: &str) -> Result<Vec<Entry>, ReportError> {
    let mut url = api_root.to_string();
    url.push_str("entries/date-prefix?datePrefix=");
    url.push_str(date_prefix);
    debug!("URL: [{url}]");
    let client = reqwest_b::Client::new();
    let response = client
        .post(url)
        .send()
        .map_err(|source| e!(HttpError { source }))?;
    let entries: Vec<Entry> =
        serde_json::from_reader(response).map_err(|source| e!(JsonError { source }))?;
    Ok(entries)
}

#[stack_error(derive, add_meta, std_sources)]
enum ReportError {
    HttpError { source: reqwest::Error },
    JsonError { source: serde_json::Error },
}
