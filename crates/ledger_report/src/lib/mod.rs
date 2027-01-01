use std::{
    collections::{HashMap, HashSet},
    fmt::Display,
    sync::{LazyLock, RwLock},
};

use log::{debug, info, trace, warn};
use n0_error::{AnyError, e, stack_error};
use reqwest::blocking as reqwest_b;
use serde::{Deserialize, Serialize};

use ReportError::*;

use crate::CompoundType::{Nontrivial, Trivial};

const DEFAULT_API_ROOT: &str = "http://ledger.local.sollunae.net:30021/api/";

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct Account {
    account: String,
    bank: String,
    depth: usize,
    key: String,
    label: String,
}

static ACCOUNTS: RwLock<LazyLock<HashMap<String, Account>>> =
    RwLock::new(LazyLock::new(|| HashMap::new()));

impl Display for Account {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_fmt(format_args!("[Account: {}: {}]", self.key, self.label))
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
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

impl Entry {
    fn is_green(&self) -> bool {
        self.compound_id.is_none() || self.balance_matches_intention || self.intended_jar == "*"
    }

    fn summarize(&self) -> String {
        format!(
            "[Entry: {} {} {} {} {} {}]",
            self.key, self.debit_credit, self.amount, self.jar, self.intended_jar, self.remarks
        )
    }

    fn is_hidden(&self) -> bool {
        if let (Some(_), Some(_)) = (
            account_depth(&self.account),
            account_depth(&self.contra_account),
        ) {
            self.amount_cents >= 0
        } else {
            false
        }
    }
}

impl Display for Entry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.summarize())
    }
}

#[derive(PartialEq, Debug)]
enum CompoundType {
    Trivial,
    Nontrivial,
}

struct CompoundData {
    compound_id: String,
    compound_type: CompoundType,
    amounts: HashMap<String, i32>,
}

impl CompoundData {
    fn new(compound_id: &str) -> Self {
        let compound_id = compound_id.to_owned();
        CompoundData {
            compound_id,
            compound_type: Trivial,
            amounts: HashMap::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
struct Compound {
    balance: HashMap<String, i32>,
    balance_matches_intention: bool,
    id: String,
    intended_jar: Option<String>,
    key: Option<String>,
    members: HashMap<String, CompoundMember>,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
struct CompoundMember {
    amount_cents: i32,
    contra_jar: String,
    id: String,
    jar: String,
    key: String,
}

impl From<&Compound> for CompoundData {
    fn from(value: &Compound) -> Self {
        let mut compound_data = CompoundData::new(&value.id);
        for (jar, amount) in &value.balance {
            update_amount(&value.id, &mut compound_data, jar, *amount);
        }
        if value.members.len() > 1 {
            compound_data.compound_type = Nontrivial;
        }
        compound_data
    }
}

pub struct LedgerData {
    raw_entries: Vec<Entry>,
    entry_map: HashMap<String, Entry>,
    compound_entries: HashMap<String, Vec<String>>,
    first_in_compound: HashSet<String>,
    compound_map: HashMap<String, CompoundData>,
}

impl LedgerData {
    fn new(raw_entries: Vec<Entry>) -> Self {
        LedgerData {
            raw_entries,
            entry_map: HashMap::new(),
            compound_entries: HashMap::new(),
            first_in_compound: HashSet::new(),
            compound_map: HashMap::new(),
        }
    }
}

pub fn prepare_data(api_root: Option<&str>, date_prefix: &str) -> Result<LedgerData, AnyError> {
    let api_root = api_root.unwrap_or(DEFAULT_API_ROOT);
    info!("Generate report: [{date_prefix}]: [{api_root}]");

    init_accounts(api_root)?;

    let raw_entries = get_entries(api_root, date_prefix)?;
    let mut ledger_data = LedgerData::new(raw_entries);

    prepare_compound_entries(&mut ledger_data);
    prepare_compound_map(&mut ledger_data);
    fix_incomplete(&mut ledger_data, api_root)?;

    Ok(ledger_data)
}

fn init_accounts(api_root: &str) -> Result<(), ReportError> {
    let mut url = api_root.to_string();
    url.push_str("accounts");
    debug!("Accounts URL: [{url}]");
    let response = reqwest_b::get(url).map_err(|source| e!(HttpError { source }))?;
    let accounts: Vec<Account> =
        serde_json::from_reader(response).map_err(|source| e!(JsonError { source }))?;
    let mut account_map = ACCOUNTS.write().map_err(|e| {
        e!(RuntimeError {
            message: format!("{e:?}")
        })
    })?;
    for account in &accounts {
        debug!("{account}");
        account_map.insert(account.account.clone(), account.clone());
    }
    Ok(())
}

fn get_entries(api_root: &str, date_prefix: &str) -> Result<Vec<Entry>, ReportError> {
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

fn account_depth(account_number: &str) -> Option<usize> {
    if let Ok(account) = ACCOUNTS.read() {
        account.get(account_number).map(|a| a.depth)
    } else {
        None
    }
}

fn account_jar(account_number: &str) -> Option<String> {
    if let Ok(account) = ACCOUNTS.read() {
        account.get(account_number).map(|a| a.key.clone())
    } else {
        None
    }
}

fn prepare_compound_entries(ledger_data: &mut LedgerData) {
    let entry_map = &mut ledger_data.entry_map;
    let compound_entries = &mut ledger_data.compound_entries;
    let first_in_compound = &mut ledger_data.first_in_compound;
    for entry in &ledger_data.raw_entries {
        if entry.is_hidden() {
            continue;
        }
        debug!("{entry}");
        let entry_id = &entry.id;
        entry_map.insert(entry_id.clone(), entry.clone());
        if let Some(compound_id) = &entry.compound_id {
            if let Some(value) = compound_entries.get_mut(compound_id) {
                trace!("Add to compound: {compound_id}: {entry_id}");
                value.push(entry_id.clone());
            } else {
                trace!("First for compound: {compound_id}: {entry_id}");
                first_in_compound.insert(entry_id.clone());
                compound_entries.insert(compound_id.clone(), vec![entry_id.clone()]);
            }
        }
    }
}

fn prepare_compound_map(ledger_data: &mut LedgerData) {
    for entry in &ledger_data.raw_entries {
        if entry.is_hidden() {
            continue;
        }
        update_amounts(entry, &mut ledger_data.compound_map);
        warn_incorrect(entry, ledger_data);
    }
}

fn update_amounts(entry: &Entry, compound_map: &mut HashMap<String, CompoundData>) {
    if let Some(c_id) = &entry.compound_id {
        debug!("Update: {}: {}", entry.key, c_id);
        if let Some(mut data) = compound_map.get_mut(c_id) {
            update_amount(c_id, &mut data, &entry.jar, entry.amount_cents);
            update_amount(c_id, &mut data, &entry.contra_jar, -entry.amount_cents);
            data.compound_type = Nontrivial;
        } else {
            let mut data = CompoundData::new(c_id);
            update_amount(c_id, &mut data, &entry.jar, entry.amount_cents);
            update_amount(c_id, &mut data, &entry.contra_jar, -entry.amount_cents);
            compound_map.insert(c_id.clone(), data);
        }
    }
}

fn update_amount(compound_id: &str, compound_data: &mut CompoundData, jar: &str, amount: i32) {
    if let Some(data) = compound_data.amounts.get_mut(jar) {
        *data += amount;
        debug!(
            "Updated: {}[{}] += {} -> {}",
            compound_id, jar, amount, data
        );
    } else {
        compound_data.amounts.insert(jar.to_string(), amount);
        debug!("Inserted: {}[{}] -> {}", compound_id, jar, amount);
    }
}

fn warn_incorrect(entry: &Entry, ledger_data: &LedgerData) {
    if entry.is_green() {
        return;
    }
    let first_in_compound = &ledger_data.first_in_compound;
    if entry.compound_id.is_some() && !first_in_compound.contains(&entry.id) {
        // Warn only once for each compound
        return;
    }
    let compound_entries = &ledger_data.compound_entries;
    let entry_map = &ledger_data.entry_map;
    if let Some(compound_id) = &entry.compound_id {
        if let Some(list) = compound_entries.get(compound_id) {
            warn!("Not correctly mapped to jar*: [");
            for part in list {
                if let Some(entry) = &entry_map.get(part) {
                    warn!("  {entry}");
                }
            }
            warn!("]");
            return;
        }
    }
    warn!("Not correctly mapped to jar: [");
    warn!("  {entry}");
    warn!("]");
}

fn fix_incomplete(ledger_data: &mut LedgerData, api_root: &str) -> Result<(), ReportError> {
    let compound_map = &mut ledger_data.compound_map;
    let first_in_compound = &ledger_data.first_in_compound;
    for entry in &ledger_data.raw_entries {
        if entry.is_hidden() {
            continue;
        }
        if entry.compound_id.is_some() && !first_in_compound.contains(&entry.id) {
            continue;
        }
        if let Some(compound_id) = &entry.compound_id {
            let incomplete = if let Some(compound_data) = compound_map.get(compound_id) {
                let acc_jar = account_jar(&entry.account).unwrap_or("".to_owned());
                let c_type = &compound_data.compound_type;
                if *c_type == CompoundType::Trivial {
                    debug!(
                        "{}: {}: {:?}: {} =?= {}",
                        entry.key, compound_id, c_type, entry.jar, acc_jar
                    );
                    entry.intended_jar != entry.jar || entry.jar != acc_jar
                } else if entry.balance_matches_intention {
                    let jar_count = jar_count(compound_data);
                    debug!("{}: {}: {}", entry.key, compound_id, jar_count);
                    jar_count != 1
                } else {
                    false
                }
            } else {
                debug!("{}: {}", entry.key, compound_id);
                true
            };
            if incomplete {
                warn!("Possibly incomplete: {}: {}", entry.key, compound_id);
                let compound = get_compound(api_root, compound_id)?;
                let compound_data: CompoundData = (&compound).into();
                for (jar, amount) in compound_data.amounts.iter() {
                    debug!("  {}: {} ({})", jar, amount, compound_id);
                }
                compound_map.insert(compound_id.to_owned(), compound_data);
            }
        };
    }
    Ok(())
}

fn get_compound(api_root: &str, compound_id: &str) -> Result<Compound, ReportError> {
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

pub fn report(ledger_data: &LedgerData, jar: Option<&str>) {
    let compound_map = &ledger_data.compound_map;
    let first_in_compound = &ledger_data.first_in_compound;
    for entry in &ledger_data.raw_entries {
        if entry.is_hidden() {
            continue;
        }
        if entry.compound_id.is_some() && !first_in_compound.contains(&entry.id) {
            continue;
        }
        if let Some(compound_data) = entry.compound_id.as_ref().and_then(|c| compound_map.get(c)) {
            if let Some(j) = jar
                && !compound_data.amounts.contains_key(j)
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
                && entry.jar != j
                && entry.contra_jar != j
            {
                continue;
            }
            show_entry(entry);
        }
    }
}

fn jar_count(compound_data: &CompoundData) -> usize {
    compound_data
        .amounts
        .iter()
        .filter(|(k, _)| *k != "*")
        .filter(|(_, v)| **v != 0)
        .count()
}

fn show_complex_compound(entry: &Entry, compound_data: &CompoundData) {
    let color = if entry.is_green() { "green" } else { "red" };
    let c_id = entry.compound_id.as_deref().unwrap_or_default();
    info!(
        "{:14} ({color:5}) ({:?} {}) [",
        entry.key, compound_data.compound_type, c_id
    );
    for (jar, data) in &compound_data.amounts {
        if *data != 0 {
            info!("  {jar}: {data} ({})", c_id);
        }
    }
    info!("]");
}
fn show_simple_compound(entry: &Entry, compound_data: &CompoundData) {
    let color = if entry.is_green() { "green" } else { "red" };
    let c_id = entry.compound_id.as_deref().unwrap_or_default();
    for (jar, data) in &compound_data.amounts {
        if *data != 0 && jar != "*" {
            let (arrow, amount) = as_arrow(entry.amount_cents);
            info!(
                "{:14} ({color:5}) {} {} {} {} * ({:?} {})",
                entry.key, jar, arrow, amount, arrow, compound_data.compound_type, c_id
            );
            break;
        }
    }
}

fn show_entry(entry: &Entry) {
    let color = if entry.is_green() { "green" } else { "red" };
    let (arrow, amount) = as_arrow(entry.amount_cents);
    info!(
        "{:14} ({color:5}) {} {} {} {} {}",
        entry.key, entry.jar, arrow, amount, arrow, entry.contra_jar
    );
}

fn as_arrow(amount: i32) -> (&'static str, u32) {
    if amount > 0 {
        ("<-", amount as u32)
    } else {
        ("->", -amount as u32)
    }
}

pub fn extract_jar(ledger_data: &LedgerData, jar: &str) {
    info!("\n");
    info!("Extract payment entries");
    let compound_map = &ledger_data.compound_map;
    let first_in_compound = &ledger_data.first_in_compound;
    let compound_entries = &ledger_data.compound_entries;
    let entry_map = &ledger_data.entry_map;
    for entry in &ledger_data.raw_entries {
        debug!("Entry: {}", entry.key);
        if entry.is_hidden() {
            debug!("Hidden: {}", entry.key);
            continue;
        }
        if entry.compound_id.is_some() && !first_in_compound.contains(&entry.id) {
            debug!("Trailing: {}", entry.key);
            continue;
        }
        if let Some(compound_data) = entry.compound_id.as_ref().and_then(|c| compound_map.get(c)) {
            if !belongs_to_jar(jar, entry, compound_data) || jar_count(compound_data) > 1 {
                let jars = list_keys(&compound_data.amounts);
                debug!(
                    "Wrong jar: {}: [{}]: ({})",
                    entry.key, jars, compound_data.compound_id
                );
                continue;
            }
            let empty = vec![];
            for entry_id in compound_entries
                .get(&compound_data.compound_id)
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
    entry.intended_jar == jar
        || compound_data
            .amounts
            .get(jar)
            .map(|a| *a != 0)
            .unwrap_or(false)
}

fn show_extracted_entry(entry: &Entry, jar: Option<&str>) {
    if entry.is_green() && jar.map(|j| entry.jar == j).unwrap_or(true) && entry.contra_jar == "*" {
        // info!("{entry}");
        let formatted = format_amount(entry.amount_cents);
        let t_desc = truncate(&entry.description, 20);
        let t_remarks = truncate(&entry.remarks, 85);
        info!(
            "{:13} {:>10} {:22} {:20} {:85}",
            entry.key, formatted, entry.contra_account, t_desc, t_remarks
        );
    } else {
        debug!(
            "Wrong jars: [{:?}] [{}] [{}]",
            jar, entry.jar, entry.contra_jar
        );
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
