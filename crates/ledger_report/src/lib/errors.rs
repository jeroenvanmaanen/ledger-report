use n0_error::stack_error;

#[stack_error(derive, add_meta, std_sources)]
pub enum ReportError {
    RuntimeError { message: String },
    HttpError { source: reqwest::Error },
    HttpFailedError { status: reqwest::StatusCode },
    JsonError { source: serde_json::Error },
}
