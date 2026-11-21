//! Global search service (CHG-175): the tauri-era `text_search` /
//! `filename_search` / `replace_in_files` / `text_search_diagnostics`
//! contract, reached through the kernel's `/v1/domain/commands` port with
//! the same WS method names. Request assembly is pure (the wire contract
//! is testable); fetches run one-shot background threads feeding a bounded
//! channel — the GUI thread never blocks on a repo-wide walk.

use std::sync::mpsc::{channel, Receiver};

use serde_json::{json, Value};

use ridge_core::fs::search::{InvalidGlob, ReplaceStats, SearchResult};
use ridge_kernel::client;
use ridge_kernel::registry::KernelEndpoint;

/// One text-search invocation's option set.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchQuery {
    pub query: String,
    pub case_sensitive: bool,
    pub use_regex: bool,
    pub whole_word: bool,
    pub max_results: Option<usize>,
    pub include_globs: Vec<String>,
    pub exclude_globs: Vec<String>,
}

/// Split a comma-separated glob field into trimmed, non-empty patterns.
pub fn split_globs(field: &str) -> Vec<String> {
    field
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect()
}

/// The `/v1/domain/commands` envelope (the desktop/LAN WS command shape).
/// `roots` scopes the command's sandbox; `connection` must be a UUID (the
/// kernel rejects anything else with 400).
pub fn command_request(method: &str, args: Value, roots: &[String], connection: &str) -> Value {
    json!({
        "method": method,
        "args": args,
        "native": true,
        "roots": roots,
        "connectionId": connection,
    })
}

/// `text_search` args (the `TextSearchArgs` wire projection).
pub fn text_search_args(root: &str, options: &SearchQuery) -> Value {
    json!({
        "root": root,
        "query": options.query,
        "caseSensitive": options.case_sensitive,
        "useRegex": options.use_regex,
        "wholeWord": options.whole_word,
        "maxResults": options.max_results,
        "includeGlobs": options.include_globs,
        "excludeGlobs": options.exclude_globs,
    })
}

pub fn filename_search_args(root: &str, pattern: &str) -> Value {
    json!({ "root": root, "pattern": pattern })
}

pub fn replace_args(
    root: &str,
    search: &str,
    replace: &str,
    files: &[String],
    case_sensitive: bool,
    use_regex: bool,
) -> Value {
    json!({
        "root": root,
        "search": search,
        "replace": replace,
        "files": files,
        "caseSensitive": case_sensitive,
        "useRegex": use_regex,
    })
}

pub fn diagnostics_args(include: &[String], exclude: &[String]) -> Value {
    json!({ "includeGlobs": include, "excludeGlobs": exclude })
}

/// One completed background operation.
#[derive(Debug)]
pub enum SearchOutcome {
    Text {
        results: Vec<SearchResult>,
        bad_globs: Vec<InvalidGlob>,
    },
    Filenames(Vec<String>),
    Replaced(ReplaceStats),
    Failed(String),
}

pub struct SearchService {
    endpoint: KernelEndpoint,
    rx: Option<Receiver<SearchOutcome>>,
    connection: String,
}

impl SearchService {
    pub fn new(endpoint: KernelEndpoint) -> Self {
        Self {
            endpoint,
            rx: None,
            connection: uuid::Uuid::new_v4().to_string(),
        }
    }

    /// Background text search + glob diagnostics in one flight.
    pub fn text_search(&mut self, root: &str, options: &SearchQuery) {
        let endpoint = self.endpoint.clone();
        let connection = self.connection.clone();
        let roots = vec![root.to_string()];
        let body = command_request(
            "text_search",
            text_search_args(root, options),
            &roots,
            &connection,
        );
        let diagnostics = command_request(
            "text_search_diagnostics",
            diagnostics_args(&options.include_globs, &options.exclude_globs),
            &roots,
            &connection,
        );
        let (tx, rx) = channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let bad_globs = call(&endpoint, diagnostics)
                .and_then(|value| {
                    serde_json::from_value(value).map_err(|error| error.to_string())
                })
                .unwrap_or_default();
            let outcome = match call(&endpoint, body) {
                Ok(value) => match serde_json::from_value(value) {
                    Ok(results) => SearchOutcome::Text { results, bad_globs },
                    Err(error) => SearchOutcome::Failed(error.to_string()),
                },
                Err(error) => SearchOutcome::Failed(error),
            };
            let _ = tx.send(outcome);
        });
    }

    /// Background filename (glob) search.
    pub fn filename_search(&mut self, root: &str, pattern: &str) {
        let endpoint = self.endpoint.clone();
        let connection = self.connection.clone();
        let roots = vec![root.to_string()];
        let body = command_request(
            "filename_search",
            filename_search_args(root, pattern),
            &roots,
            &connection,
        );
        let (tx, rx) = channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let outcome = match call(&endpoint, body) {
                Ok(value) => match serde_json::from_value(value) {
                    Ok(filenames) => SearchOutcome::Filenames(filenames),
                    Err(error) => SearchOutcome::Failed(error.to_string()),
                },
                Err(error) => SearchOutcome::Failed(error),
            };
            let _ = tx.send(outcome);
        });
    }

    /// Background replace over the checked files.
    pub fn replace(
        &mut self,
        root: &str,
        search: &str,
        replace: &str,
        files: &[String],
        case_sensitive: bool,
        use_regex: bool,
    ) {
        let endpoint = self.endpoint.clone();
        let connection = self.connection.clone();
        let roots = vec![root.to_string()];
        let body = command_request(
            "replace_in_files",
            replace_args(root, search, replace, files, case_sensitive, use_regex),
            &roots,
            &connection,
        );
        let (tx, rx) = channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let outcome = match call(&endpoint, body) {
                Ok(value) => match serde_json::from_value(value) {
                    Ok(stats) => SearchOutcome::Replaced(stats),
                    Err(error) => SearchOutcome::Failed(error.to_string()),
                },
                Err(error) => SearchOutcome::Failed(error),
            };
            let _ = tx.send(outcome);
        });
    }

    /// Non-blocking drain of the newest outcome.
    pub fn poll(&mut self) -> Option<SearchOutcome> {
        let mut latest = None;
        if let Some(rx) = &self.rx {
            while let Ok(outcome) = rx.try_recv() {
                latest = Some(outcome);
            }
        }
        latest
    }
}

/// One POST to the command port; returns the `value` payload or the
/// `error.message` (the `{ok, value, error}` reply contract).
fn call(endpoint: &KernelEndpoint, body: Value) -> Result<Value, String> {
    let reply = client::request_json(endpoint, "POST", "/v1/domain/commands", Some(&body))
        .map_err(|error| error.to_string())?;
    if reply.get("ok").and_then(Value::as_bool) == Some(true) {
        Ok(reply.get("value").cloned().unwrap_or(Value::Null))
    } else {
        Err(reply
            .pointer("/error/message")
            .and_then(Value::as_str)
            .unwrap_or("search command failed")
            .to_string())
    }
}
