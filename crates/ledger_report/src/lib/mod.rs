use log::info;
use n0_error::AnyError;

const DEFAULT_API_ROOT: &str = "http://ledger.local.sollunae.net:30021/api/";

pub fn report(api_root: Option<&str>, date_prefix: &str) -> Result<(), AnyError> {
    let api_root = api_root.unwrap_or(DEFAULT_API_ROOT);
    info!("Generate report: [{date_prefix}]: [{api_root}]");
    Ok(())
}
