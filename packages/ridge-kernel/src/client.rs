//! Shell-neutral discovery and health probes for the kernel control plane.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use crate::registry::{clear_registry, read_endpoint, KernelEndpoint};
use ridge_core::commands::git::{
    BlameLine, BranchInfo, CommitFileEntry, CommitNode, FileCommit, GitDiffSummary,
    GitFileVersions, GitRepoInfo, ScmRepoStatus, StashEntry,
};

/// Shared LAN trust policy: system/public roots plus this installation's trusted Ridge CA.
pub fn lan_tls_config() -> Result<std::sync::Arc<rustls::ClientConfig>, String> {
    lan_tls_config_from_native(rustls_native_certs::load_native_certs())
}
fn lan_tls_config_from_native(native:rustls_native_certs::CertificateResult) -> Result<std::sync::Arc<rustls::ClientConfig>, String> {
    if !native.errors.is_empty(){return Err("system certificate store could not be read".into());}
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    for cert in native.certs {roots.add(cert).map_err(|_|"invalid system CA certificate")?;}
    if let Some(ca) = ridge_remote::tls::ca_cert_der() {
        roots.add(ca.into()).map_err(|_| "invalid local Ridge CA")?;
    }
    let config = rustls::ClientConfig::builder_with_provider(std::sync::Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions().map_err(|_| "TLS initialization failed")?
        .with_root_certificates(roots).with_no_client_auth();
    Ok(std::sync::Arc::new(config))
}

/// Private canonical stream with an exact live workspace/pane binding.
pub async fn connect_terminal_stream(endpoint:KernelEndpoint,workspace:uuid::Uuid,pane:uuid::Uuid,activation:u64)
    ->Result<tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>,String> {
    connect_terminal_stream_for(endpoint,workspace,pane,activation,"legacy").await
}
pub async fn connect_terminal_stream_for(endpoint:KernelEndpoint,workspace:uuid::Uuid,pane:uuid::Uuid,activation:u64,connection:&str)
    ->Result<tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>,String> {
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    if activation==0||activation>9_007_199_254_740_991 {return Err("invalid terminal activation".into());}
    let checked=endpoint.clone();
    let ptys=tokio::task::spawn_blocking(move||list_domain_ptys(&checked)).await.map_err(|error|error.to_string())??;
    if !ptys.iter().any(|pty|pty.pty_id==pane&&pty.workspace_id==Some(workspace)) {
        let checked=endpoint.clone();let metadata=tokio::task::spawn_blocking(move||request_json(&checked,"GET",&format!("/v1/domain/workspaces/{workspace}"),None)).await.map_err(|error|error.to_string())??;
        if metadata["foreignPanes"].get(pane.to_string()).is_none(){return Err("terminal outside workspace".into());}
    }
    let mut url=url::Url::parse(&format!("ws://127.0.0.1:{}/v1/domain/ptys/{pane}/terminal/stream",endpoint.port)).map_err(|error|error.to_string())?;
    url.query_pairs_mut().append_pair("activation",&activation.to_string()).append_pair("connection",connection).append_pair("workspace",&workspace.to_string());
    let mut request=url.as_str().into_client_request().map_err(|error|error.to_string())?;
    request.headers_mut().insert("x-ridge-kernel-token",endpoint.token.parse().map_err(|_|"invalid Runtime authorization")?);
    tokio::time::timeout(Duration::from_secs(5),tokio_tungstenite::connect_async(request)).await
        .map_err(|_|"terminal stream connection timed out".to_string())?.map(|connected|connected.0).map_err(|error|error.to_string())
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct KernelPtyInfo {
    pub id: uuid::Uuid,
    pub pty_id: uuid::Uuid,
    pub workspace_id: Option<uuid::Uuid>,
    pub role: String,
    #[serde(default)]
    pub program: Option<String>,
    pub launch_profile: Option<String>,
    pub cwd: Option<String>,
    pub status: String,
    #[serde(default)]
    pub child_pid: Option<u32>,
    #[serde(default)]
    pub child_start_instance: Option<String>,
    pub cols: u16,
    pub rows: u16,
    pub oldest_seq: u64,
    pub next_seq: u64,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
struct KernelPtyListResponse {
    ptys: Vec<KernelPtyInfo>,
}

pub struct DomainPtyLaunch<'a> {
    pub pty_id: uuid::Uuid,
    pub program: Option<&'a str>,
    pub args: &'a [String],
    pub cwd: Option<&'a str>,
    pub workspace_id: Option<uuid::Uuid>,
    pub role: &'a str,
    pub launch_profile: Option<&'a str>,
    pub env: Option<&'a HashMap<String, String>>,
    pub cols: Option<u16>,
    pub rows: Option<u16>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
struct KernelPtyLeaseResponse {
    lease_id: uuid::Uuid,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
struct KernelPtyCreateResponse {
    pty_id: uuid::Uuid,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KernelPtyOutput {
    Data(Vec<u8>),
    Timeout,
    Lagged,
}

pub const KERNEL_HOST_ARG: &str = "--ridge-kernel-host";
pub const KERNEL_PROTOCOL_VERSION: u64 = 1;
/// Bound request handlers that may spawn or configure a PTY without turning
/// a stalled kernel into an unbounded caller wait.
pub const KERNEL_REQUEST_TIMEOUT_MS: u64 = 5_000;

/// Read-only domain projections shared by desktop and headless shells.
///
/// These are deliberately smaller than the shell-owned workspace/teammate
/// models: the kernel owns stable identity and topology, while each shell may
/// decorate the projection with UI-only names or window claims. Keeping the
/// decoder here gives future callers one authenticated, source-checked seam
/// without silently replacing the existing shell state.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct KernelWorkspaceSnapshot {
    pub active: Option<String>,
    #[serde(default)]
    pub workspaces: Vec<String>,
    #[serde(default)]
    pub entries: Vec<ridge_core::commands::workspace::WorkspaceEntry>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct KernelAgentRosterSnapshot {
    pub leader_id: Option<String>,
    #[serde(default)]
    pub roster: Vec<ridge_core::teammate::model::Teammate>,
    #[serde(default)]
    pub agent_identities: Vec<ridge_core::teammate::communication::AgentIdentity>,
}

/// Kernel-owned registered remote-host topology. Credentials and live
/// transport handles are intentionally absent from the shared domain record;
/// shells may rebuild those process-local adapters from this projection.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct KernelRemoteHostsSnapshot {
    #[serde(default)]
    pub hosts: Vec<ridge_core::remote::HostRecord>,
}

/// Result of one kernel-validated remote-session attachment transition.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct KernelRemoteHostSessionMutation {
    pub host_id: String,
    pub session_id: String,
    pub attached: bool,
}

/// Exact identity-set comparison between the kernel projection and a shell's
/// visible projection. No names, ordering, or UI-only decorations participate.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DomainIdentityDiff {
    pub intersection: Vec<String>,
    pub only_kernel: Vec<String>,
    pub only_shell: Vec<String>,
}

/// Explicit stable-key evidence that the two projections disagree on an
/// entity identity. The comparator never infers this from list position.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DomainIdentityMismatch {
    pub scope: String,
    pub key: String,
    pub kernel_id: String,
    pub shell_id: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DomainConvergenceReport {
    pub workspaces: DomainIdentityDiff,
    pub agents: DomainIdentityDiff,
    pub identity_mismatches: Vec<DomainIdentityMismatch>,
}

fn checked_identity_set(scope: &str, ids: &[String]) -> Result<BTreeSet<String>, String> {
    let mut result = BTreeSet::new();
    for id in ids {
        if id.trim().is_empty() {
            return Err(format!("{scope} projection contains an empty identity"));
        }
        if !result.insert(id.clone()) {
            return Err(format!(
                "{scope} projection contains duplicate identity {id}"
            ));
        }
    }
    Ok(result)
}

fn identity_diff(
    kernel_scope: &str,
    kernel_ids: &[String],
    shell_ids: &[String],
) -> Result<DomainIdentityDiff, String> {
    let kernel = checked_identity_set(&format!("kernel {kernel_scope}"), kernel_ids)?;
    let shell = checked_identity_set(&format!("shell {kernel_scope}"), shell_ids)?;
    Ok(DomainIdentityDiff {
        intersection: kernel.intersection(&shell).cloned().collect(),
        only_kernel: kernel.difference(&shell).cloned().collect(),
        only_shell: shell.difference(&kernel).cloned().collect(),
    })
}

/// Build a fail-visible, read-only convergence report. `identity_mismatches`
/// must come from an explicit stable key (for example pane ID); this function
/// deliberately does not guess mismatches from list ordering or set gaps.
pub fn build_domain_convergence_report(
    kernel_workspaces: &[String],
    shell_workspaces: &[String],
    kernel_agents: &[String],
    shell_agents: &[String],
    identity_mismatches: &[DomainIdentityMismatch],
) -> Result<DomainConvergenceReport, String> {
    for mismatch in identity_mismatches {
        if mismatch.scope.trim().is_empty()
            || mismatch.key.trim().is_empty()
            || mismatch.kernel_id.trim().is_empty()
            || mismatch.shell_id.trim().is_empty()
        {
            return Err("identity mismatch contains an empty field".to_string());
        }
        if mismatch.kernel_id == mismatch.shell_id {
            return Err(format!(
                "identity mismatch {}:{} has equal IDs {}",
                mismatch.scope, mismatch.key, mismatch.kernel_id
            ));
        }
    }
    let mut mismatches = identity_mismatches.to_vec();
    mismatches.sort_by(|left, right| {
        (&left.scope, &left.key, &left.kernel_id, &left.shell_id).cmp(&(
            &right.scope,
            &right.key,
            &right.kernel_id,
            &right.shell_id,
        ))
    });
    Ok(DomainConvergenceReport {
        workspaces: identity_diff("workspace", kernel_workspaces, shell_workspaces)?,
        agents: identity_diff("agent", kernel_agents, shell_agents)?,
        identity_mismatches: mismatches,
    })
}

/// Fetch both kernel-owned projections, then compare them with the shell's
/// visible IDs. Errors remain visible to the caller; no fallback to shell
/// state or persistence is performed.
pub fn read_domain_convergence(
    endpoint: &KernelEndpoint,
    shell_workspaces: &[String],
    shell_agents: &[String],
    identity_mismatches: &[DomainIdentityMismatch],
) -> Result<DomainConvergenceReport, String> {
    let kernel_workspaces = read_domain_workspaces(endpoint)?;
    let kernel_agents = read_domain_agent_roster(endpoint)?;
    let kernel_agent_ids = kernel_agents
        .roster
        .iter()
        .map(|agent| agent.id.clone())
        .collect::<Vec<_>>();
    build_domain_convergence_report(
        &kernel_workspaces.workspaces,
        shell_workspaces,
        &kernel_agent_ids,
        shell_agents,
        identity_mismatches,
    )
}

fn decode_domain_snapshot<T: DeserializeOwned>(value: Value) -> Result<T, String> {
    if value.get("ok").and_then(Value::as_bool) != Some(true) {
        return Err(value
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("kernel domain request failed")
            .to_string());
    }
    if value.get("source").and_then(Value::as_str) != Some("ridge-kernel") {
        return Err("kernel domain response has unexpected source".to_string());
    }
    serde_json::from_value(value).map_err(|error| format!("decode kernel domain response: {error}"))
}

fn decode_domain_git_status(value: Value) -> Result<Option<ScmRepoStatus>, String> {
    if value.get("ok").and_then(Value::as_bool) != Some(true) {
        return Err(value
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("kernel Git status request failed")
            .to_string());
    }
    if value.get("source").and_then(Value::as_str) != Some("ridge-kernel") {
        return Err("kernel Git status response has unexpected source".to_string());
    }
    if value.get("is_repo").and_then(Value::as_bool) != Some(true) {
        return Ok(None);
    }
    let status = value
        .get("status")
        .cloned()
        .ok_or_else(|| "kernel Git status response omitted status".to_string())?;
    serde_json::from_value(status)
        .map(Some)
        .map_err(|error| format!("decode kernel Git status response: {error}"))
}

fn decode_domain_git_branches(value: Value) -> Result<Option<Vec<BranchInfo>>, String> {
    if value.get("ok").and_then(Value::as_bool) != Some(true) {
        return Err(value
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("kernel Git branches request failed")
            .to_string());
    }
    if value.get("source").and_then(Value::as_str) != Some("ridge-kernel") {
        return Err("kernel Git branches response has unexpected source".to_string());
    }
    if value.get("is_repo").and_then(Value::as_bool) != Some(true) {
        return Ok(None);
    }
    let branches = value
        .get("branches")
        .cloned()
        .ok_or_else(|| "kernel Git branches response omitted branches".to_string())?;
    serde_json::from_value(branches)
        .map(Some)
        .map_err(|error| format!("decode kernel Git branches response: {error}"))
}

fn decode_domain_git_stashes(value: Value) -> Result<Option<Vec<StashEntry>>, String> {
    if value.get("ok").and_then(Value::as_bool) != Some(true) {
        return Err(value
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("kernel Git stashes request failed")
            .to_string());
    }
    if value.get("source").and_then(Value::as_str) != Some("ridge-kernel") {
        return Err("kernel Git stashes response has unexpected source".to_string());
    }
    if value.get("is_repo").and_then(Value::as_bool) != Some(true) {
        return Ok(None);
    }
    let stashes = value
        .get("stashes")
        .cloned()
        .ok_or_else(|| "kernel Git stashes response omitted stashes".to_string())?;
    serde_json::from_value(stashes)
        .map(Some)
        .map_err(|error| format!("decode kernel Git stashes response: {error}"))
}

fn decode_domain_git_diff_summary(value: Value) -> Result<Option<GitDiffSummary>, String> {
    if value.get("ok").and_then(Value::as_bool) != Some(true) {
        return Err(value
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("kernel Git diff summary request failed")
            .to_string());
    }
    if value.get("source").and_then(Value::as_str) != Some("ridge-kernel") {
        return Err("kernel Git diff summary response has unexpected source".to_string());
    }
    if value.get("is_repo").and_then(Value::as_bool) != Some(true) {
        return Ok(None);
    }
    let summary = value
        .get("summary")
        .cloned()
        .ok_or_else(|| "kernel Git diff summary response omitted summary".to_string())?;
    serde_json::from_value(summary)
        .map(Some)
        .map_err(|error| format!("decode kernel Git diff summary response: {error}"))
}

fn decode_domain_git_mutation(value: Value) -> Result<Value, String> {
    if value.get("ok").and_then(Value::as_bool) != Some(true) {
        return Err(value
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("kernel Git mutation failed")
            .to_string());
    }
    if value.get("source").and_then(Value::as_str) != Some("ridge-kernel") {
        return Err("kernel Git mutation response has unexpected source".to_string());
    }
    Ok(value)
}

fn decode_domain_git_read<T: DeserializeOwned>(value: Value) -> Result<Option<T>, String> {
    if value.get("ok").and_then(Value::as_bool) != Some(true) {
        return Err(value
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("kernel Git read failed")
            .to_string());
    }
    if value.get("source").and_then(Value::as_str) != Some("ridge-kernel") {
        return Err("kernel Git read response has unexpected source".to_string());
    }
    if value.get("is_repo").and_then(Value::as_bool) != Some(true) {
        return Ok(None);
    }
    let payload = value
        .get("value")
        .cloned()
        .ok_or_else(|| "kernel Git read response omitted value".to_string())?;
    serde_json::from_value(payload)
        .map(Some)
        .map_err(|error| format!("decode kernel Git read response: {error}"))
}

fn encode_query_component(value: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(byte as char);
        } else {
            encoded.push('%');
            encoded.push(HEX[(byte >> 4) as usize] as char);
            encoded.push(HEX[(byte & 0x0F) as usize] as char);
        }
    }
    encoded
}

fn git_status_path(path: &str, fast: bool) -> String {
    format!(
        "/v1/domain/git/status?path={}{}",
        encode_query_component(path),
        if fast { "&fast=1" } else { "" },
    )
}

/// Read the kernel-owned workspace identity/topology projection.
pub fn read_domain_workspaces(
    endpoint: &KernelEndpoint,
) -> Result<KernelWorkspaceSnapshot, String> {
    let value = request_json(endpoint, "GET", "/v1/domain/workspaces", None)?;
    decode_domain_snapshot(value)
}

/// Replace one kernel workspace's pane topology with the desktop's stable
/// pane tree. The shell owns PTY handles; the kernel owns the detached Remote
/// projection, so this bridge keeps both views aligned without regenerating
/// pane UUIDs.
pub fn sync_domain_workspace_topology(
    endpoint: &KernelEndpoint,
    workspace_id: uuid::Uuid,
    pane_tree: &ridge_core::workspace::pane_tree::PaneTree,
) -> Result<(), String> {
    let body = serde_json::json!({ "pane_tree": pane_tree });
    let value = request_json(
        endpoint,
        "PUT",
        &format!("/v1/domain/workspaces/{workspace_id}/topology"),
        Some(&body),
    )?;
    require_ok(value).map(|_| ())
}

/// Read the kernel-owned Agent roster projection.
pub fn read_domain_agent_roster(
    endpoint: &KernelEndpoint,
) -> Result<KernelAgentRosterSnapshot, String> {
    let value = request_json(endpoint, "GET", "/v1/domain/agents/roster", None)?;
    decode_domain_snapshot(value)
}

/// Commit a fenced Agent identity through the kernel-owned topology seam.
/// PTY-backed shells call this only after spawn/attach succeeds.
pub fn commit_domain_agent_identity(
    endpoint: &KernelEndpoint,
    identity: &ridge_core::teammate::communication::AgentIdentity,
) -> Result<(), String> {
    let body = serde_json::to_value(identity).map_err(|error| error.to_string())?;
    let value = request_json(
        endpoint,
        "POST",
        "/v1/domain/agents/identities/commit",
        Some(&body),
    )?;
    require_ok(value).map(|_| ())
}

/// Read the kernel-owned registered remote-host topology through the same
/// authenticated, source-checked seam as workspaces and Agents.
pub fn read_domain_remote_hosts(
    endpoint: &KernelEndpoint,
) -> Result<KernelRemoteHostsSnapshot, String> {
    let value = request_json(endpoint, "GET", "/v1/domain/remote-hosts", None)?;
    decode_domain_snapshot(value)
}

/// Read one Git status snapshot from the kernel-owned Git domain. A `None`
/// result is a confirmed non-Git path; transport, auth, malformed payload, and
/// kernel Git failures remain visible errors so callers cannot turn a broken
/// kernel into a healthy empty SCM panel.
pub fn read_domain_git_status(
    endpoint: &KernelEndpoint,
    path: &str,
) -> Result<Option<ScmRepoStatus>, String> {
    read_domain_git_status_mode(endpoint, path, false)
}

/// Read the compact Git status projection used by Remote first paint. The
/// kernel keeps repository detection and the single porcelain status spawn in
/// the same domain while skipping numstat children.
pub fn read_domain_git_status_fast(
    endpoint: &KernelEndpoint,
    path: &str,
) -> Result<Option<ScmRepoStatus>, String> {
    read_domain_git_status_mode(endpoint, path, true)
}

fn read_domain_git_status_mode(
    endpoint: &KernelEndpoint,
    path: &str,
    fast: bool,
) -> Result<Option<ScmRepoStatus>, String> {
    let value = request_json(endpoint, "GET", &git_status_path(path, fast), None)?;
    decode_domain_git_status(value)
}

/// Read the kernel-owned branch projection. `None` means the path was
/// confirmed non-Git; transport, auth, malformed payload, and Git failures
/// remain visible errors.
pub fn read_domain_git_branches(
    endpoint: &KernelEndpoint,
    path: &str,
) -> Result<Option<Vec<BranchInfo>>, String> {
    let value = request_json(
        endpoint,
        "GET",
        &format!(
            "/v1/domain/git/branches?path={}",
            encode_query_component(path)
        ),
        None,
    )?;
    decode_domain_git_branches(value)
}

/// Read the kernel-owned stash projection. `None` means the path was
/// confirmed non-Git; no local Git fallback is permitted.
pub fn read_domain_git_stashes(
    endpoint: &KernelEndpoint,
    path: &str,
) -> Result<Option<Vec<StashEntry>>, String> {
    let value = request_json(
        endpoint,
        "GET",
        &format!(
            "/v1/domain/git/stashes?path={}",
            encode_query_component(path)
        ),
        None,
    )?;
    decode_domain_git_stashes(value)
}

/// Read the aggregated diff line counts used by the desktop pane pill. A
/// `None` result is a confirmed non-Git path; transport, auth, malformed
/// payload, and kernel Git failures remain visible errors.
pub fn read_domain_git_diff_summary(
    endpoint: &KernelEndpoint,
    path: &str,
) -> Result<Option<GitDiffSummary>, String> {
    let value = request_json(
        endpoint,
        "GET",
        &format!(
            "/v1/domain/git/diff-summary?path={}",
            encode_query_component(path)
        ),
        None,
    )?;
    decode_domain_git_diff_summary(value)
}

/// Execute one allowlisted Git mutation in the kernel-owned domain. The
/// operation is encoded in the typed request body; this helper never accepts
/// arbitrary argv and never retries a write.
pub fn mutate_domain_git(endpoint: &KernelEndpoint, request: &Value) -> Result<Value, String> {
    let value = request_json(endpoint, "POST", "/v1/domain/git/mutate", Some(request))?;
    decode_domain_git_mutation(value)
}

/// Execute one typed Git read in the kernel-owned domain. Read operations use
/// the same authenticated seam as mutations so graph/history cannot re-open a
/// second Tauri Git scheduler.
pub fn read_domain_git<T: DeserializeOwned>(
    endpoint: &KernelEndpoint,
    request: &Value,
) -> Result<Option<T>, String> {
    let value = request_json(endpoint, "POST", "/v1/domain/git/read", Some(request))?;
    decode_domain_git_read(value)
}

pub fn read_domain_git_info(
    endpoint: &KernelEndpoint,
    path: &str,
) -> Result<Option<GitRepoInfo>, String> {
    read_domain_git(
        endpoint,
        &serde_json::json!({
            "operation": "info",
            "repo_root": path,
        }),
    )
}

pub fn read_domain_git_commits(
    endpoint: &KernelEndpoint,
    path: &str,
    offset: u32,
    limit: u32,
) -> Result<Option<Vec<CommitNode>>, String> {
    read_domain_git(
        endpoint,
        &serde_json::json!({
            "operation": "commits",
            "repo_root": path,
            "offset": offset,
            "limit": limit,
        }),
    )
}

pub fn read_domain_git_file_versions(
    endpoint: &KernelEndpoint,
    repo_root: &str,
    path: &str,
    cached: Option<bool>,
) -> Result<Option<GitFileVersions>, String> {
    read_domain_git(
        endpoint,
        &serde_json::json!({
            "operation": "file-versions",
            "repo_root": repo_root,
            "path": path,
            "cached": cached,
        }),
    )
}

pub fn read_domain_git_commit_files(
    endpoint: &KernelEndpoint,
    repo_root: &str,
    hash: &str,
) -> Result<Option<Vec<CommitFileEntry>>, String> {
    read_domain_git(
        endpoint,
        &serde_json::json!({
            "operation": "commit-files",
            "repo_root": repo_root,
            "hash": hash,
        }),
    )
}

pub fn read_domain_git_file_versions_at_commit(
    endpoint: &KernelEndpoint,
    repo_root: &str,
    path: &str,
    hash: &str,
) -> Result<Option<GitFileVersions>, String> {
    read_domain_git(
        endpoint,
        &serde_json::json!({
            "operation": "file-versions-at-commit",
            "repo_root": repo_root,
            "path": path,
            "hash": hash,
        }),
    )
}

pub fn read_domain_git_file_versions_between(
    endpoint: &KernelEndpoint,
    repo_root: &str,
    path: &str,
    from: &str,
    to: &str,
) -> Result<Option<GitFileVersions>, String> {
    read_domain_git(
        endpoint,
        &serde_json::json!({
            "operation": "file-versions-between",
            "repo_root": repo_root,
            "path": path,
            "from": from,
            "to": to,
        }),
    )
}

pub fn read_domain_git_compare_commits(
    endpoint: &KernelEndpoint,
    repo_root: &str,
    from: &str,
    to: &str,
) -> Result<Option<Vec<CommitFileEntry>>, String> {
    read_domain_git(
        endpoint,
        &serde_json::json!({
            "operation": "compare-commits",
            "repo_root": repo_root,
            "from": from,
            "to": to,
        }),
    )
}

pub fn read_domain_git_diff_file(
    endpoint: &KernelEndpoint,
    repo_root: &str,
    path: &str,
    cached: Option<bool>,
) -> Result<Option<String>, String> {
    read_domain_git(
        endpoint,
        &serde_json::json!({
            "operation": "diff-file",
            "repo_root": repo_root,
            "path": path,
            "cached": cached,
        }),
    )
}

pub fn read_domain_git_blame(
    endpoint: &KernelEndpoint,
    repo_root: &str,
    path: &str,
) -> Result<Option<Vec<BlameLine>>, String> {
    read_domain_git(
        endpoint,
        &serde_json::json!({
            "operation": "blame",
            "repo_root": repo_root,
            "path": path,
        }),
    )
}

pub fn read_domain_git_file_log(
    endpoint: &KernelEndpoint,
    repo_root: &str,
    path: &str,
    limit: Option<u32>,
) -> Result<Option<Vec<FileCommit>>, String> {
    read_domain_git(
        endpoint,
        &serde_json::json!({
            "operation": "file-log",
            "repo_root": repo_root,
            "path": path,
            "limit": limit,
        }),
    )
}

/// Discover PTYs owned by the long-lived kernel process.
pub fn list_domain_ptys(endpoint: &KernelEndpoint) -> Result<Vec<KernelPtyInfo>, String> {
    let value = request_json(endpoint, "GET", "/v1/domain/ptys", None)?;
    let response: KernelPtyListResponse = decode_domain_snapshot(value)?;
    Ok(response.ptys)
}

/// Create a PTY with a caller-owned stable identity. The pane UUID is the
/// reconnect key; it must not be regenerated during a normal shell rebuild.
pub fn create_domain_pty(
    endpoint: &KernelEndpoint,
    pty_id: uuid::Uuid,
    shell: Option<&str>,
    cwd: Option<&str>,
    workspace_id: Option<uuid::Uuid>,
    role: &str,
    launch_profile: Option<&str>,
) -> Result<uuid::Uuid, String> {
    let env = HashMap::new();
    create_domain_pty_with_command(
        endpoint,
        DomainPtyLaunch {
            pty_id,
            program: shell,
            args: &[],
            cwd,
            workspace_id,
            role,
            launch_profile,
            env: Some(&env),
            cols: None,
            rows: None,
        },
    )
}

/// Create a kernel-owned PTY with explicit argv/env while preserving the
/// stable pane identity used for reconnect and replay.
pub fn create_domain_pty_with_command(
    endpoint: &KernelEndpoint,
    launch: DomainPtyLaunch<'_>,
) -> Result<uuid::Uuid, String> {
    let env = launch.env.cloned().unwrap_or_default();
    let body = serde_json::json!({
        "pty_id": launch.pty_id,
        "program": launch.program,
        "shell": launch.program,
        "args": launch.args,
        "env": env,
        "cwd": launch.cwd,
        "workspace_id": launch.workspace_id,
        "role": launch.role,
        "launch_profile": launch.launch_profile,
        "cols": launch.cols,
        "rows": launch.rows,
    });
    let value = request_json(endpoint, "POST", "/v1/domain/ptys", Some(&body))?;
    let response: KernelPtyCreateResponse = decode_domain_snapshot(value)?;
    Ok(response.pty_id)
}

fn require_ok(value: Value) -> Result<Value, String> {
    if value.get("ok").and_then(Value::as_bool) == Some(true) {
        Ok(value)
    } else {
        Err(value
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("kernel PTY request failed")
            .to_string())
    }
}

/// Automation input cannot bypass an existing protocol conversation's message channel.
pub fn write_domain_agent_pty(endpoint:&KernelEndpoint,pty_id:uuid::Uuid,data:&[u8])->Result<(),String> {
    require_ok(request_json(endpoint,"POST",&format!("/v1/domain/ptys/{pty_id}/agent-write"),
        Some(&serde_json::json!({"data_b64":base64::Engine::encode(&base64::engine::general_purpose::STANDARD,data)})))?)?;
    Ok(())
}
pub fn write_domain_pty(
    endpoint: &KernelEndpoint,
    pty_id: uuid::Uuid,
    data: &[u8],
) -> Result<(), String> {
    write_domain_pty_scoped(endpoint, pty_id, None, data)
}
pub fn write_domain_pty_in_workspace(endpoint: &KernelEndpoint, pty_id: uuid::Uuid, workspace: uuid::Uuid, data: &[u8]) -> Result<(), String> {
    write_domain_pty_scoped(endpoint, pty_id, Some(workspace), data)
}
fn write_domain_pty_scoped(endpoint: &KernelEndpoint, pty_id: uuid::Uuid, workspace: Option<uuid::Uuid>, data: &[u8]) -> Result<(), String> {
    let body = serde_json::json!({
        "data_b64": base64::Engine::encode(&base64::engine::general_purpose::STANDARD, data),
        "workspace_id": workspace,
    });
    let _ = require_ok(request_json(
        endpoint,
        "POST",
        &format!("/v1/domain/ptys/{pty_id}/write"),
        Some(&body),
    )?)?;
    Ok(())
}

pub fn resize_domain_pty(
    endpoint: &KernelEndpoint,
    pty_id: uuid::Uuid,
    cols: u16,
    rows: u16,
) -> Result<(), String> {
    let body = serde_json::json!({ "cols": cols, "rows": rows });
    let _ = require_ok(request_json(
        endpoint,
        "POST",
        &format!("/v1/domain/ptys/{pty_id}/resize"),
        Some(&body),
    )?)?;
    Ok(())
}

pub fn clear_domain_pty(endpoint: &KernelEndpoint, pty_id: uuid::Uuid) -> Result<(), String> {
    let _ = require_ok(request_json(
        endpoint,
        "POST",
        &format!("/v1/domain/ptys/{pty_id}/clear"),
        Some(&serde_json::json!({})),
    )?)?;
    Ok(())
}

pub fn destroy_domain_pty(endpoint: &KernelEndpoint, pty_id: uuid::Uuid) -> Result<(), String> {
    let _ = require_ok(request_json(
        endpoint,
        "DELETE",
        &format!("/v1/domain/ptys/{pty_id}"),
        None,
    )?)?;
    Ok(())
}

pub fn scrollback_domain_pty(
    endpoint: &KernelEndpoint,
    pty_id: uuid::Uuid,
    max_bytes: usize,
) -> Result<Vec<u8>, String> {
    let value = require_ok(request_json(
        endpoint,
        "GET",
        &format!(
            "/v1/domain/ptys/{pty_id}?max_bytes={}",
            max_bytes.min(1024 * 1024)
        ),
        None,
    )?)?;
    let encoded = value
        .get("data_b64")
        .and_then(Value::as_str)
        .ok_or_else(|| "kernel PTY scrollback response missing data_b64".to_string())?;
    base64::Engine::decode(&base64::engine::general_purpose::STANDARD, encoded)
        .map_err(|error| format!("decode kernel PTY scrollback: {error}"))
}

pub fn attach_domain_pty_output(
    endpoint: &KernelEndpoint,
    pty_id: uuid::Uuid,
    after_seq: Option<u64>,
) -> Result<uuid::Uuid, String> {
    let path = match after_seq {
        Some(seq) => format!("/v1/domain/ptys/{pty_id}/output?after_seq={seq}"),
        None => format!("/v1/domain/ptys/{pty_id}/output"),
    };
    let value = request_json(endpoint, "POST", &path, None)?;
    let response: KernelPtyLeaseResponse = decode_domain_snapshot(value)?;
    Ok(response.lease_id)
}

/// Like [`poll_domain_pty_output`], but also reports the newest frame
/// sequence so a recovering client can resume its lease exactly.
pub fn poll_domain_pty_output_seqed(
    endpoint: &KernelEndpoint,
    pty_id: uuid::Uuid,
    lease_id: uuid::Uuid,
    timeout_ms: u64,
    max_frames: usize,
) -> Result<(KernelPtyOutput, Option<u64>), String> {
    let value = require_ok(request_json(
        endpoint,
        "GET",
        &format!(
            "/v1/domain/ptys/{pty_id}/output/{lease_id}?timeout_ms={}&max_frames={}",
            timeout_ms.min(1000),
            max_frames.clamp(1, crate::domain::MAX_OUTPUT_POLL_FRAMES)
        ),
        None,
    )?)?;
    match value.get("kind").and_then(Value::as_str) {
        Some("timeout") => Ok((KernelPtyOutput::Timeout, None)),
        Some("lagged") => Ok((KernelPtyOutput::Lagged, None)),
        Some("data") => {
            let mut data = Vec::new();
            let mut latest = None;
            for frame in value
                .get("frames")
                .and_then(Value::as_array)
                .ok_or_else(|| "kernel PTY output missing frames".to_string())?
            {
                let encoded = frame
                    .get("data_b64")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "kernel PTY output frame missing data_b64".to_string())?;
                data.extend(
                    base64::Engine::decode(&base64::engine::general_purpose::STANDARD, encoded)
                        .map_err(|error| format!("decode kernel PTY output: {error}"))?,
                );
                if let Some(seq) = frame.get("seq").and_then(Value::as_u64) {
                    latest = Some(seq);
                }
            }
            Ok((KernelPtyOutput::Data(data), latest))
        }
        Some(kind) => Err(format!("unknown kernel PTY output kind: {kind}")),
        None => Err("kernel PTY output missing kind".to_string()),
    }
}

pub fn poll_domain_pty_output(
    endpoint: &KernelEndpoint,
    pty_id: uuid::Uuid,
    lease_id: uuid::Uuid,
    timeout_ms: u64,
    max_frames: usize,
) -> Result<KernelPtyOutput, String> {
    poll_domain_pty_output_seqed(endpoint, pty_id, lease_id, timeout_ms, max_frames)
        .map(|(output, _)| output)
}

pub fn resync_domain_pty_output(
    endpoint: &KernelEndpoint,
    pty_id: uuid::Uuid,
    lease_id: uuid::Uuid,
) -> Result<(), String> {
    let _ = require_ok(request_json(
        endpoint,
        "POST",
        &format!("/v1/domain/ptys/{pty_id}/output/{lease_id}/resync"),
        None,
    )?)?;
    Ok(())
}

pub fn detach_domain_pty_output(
    endpoint: &KernelEndpoint,
    pty_id: uuid::Uuid,
    lease_id: uuid::Uuid,
) -> Result<(), String> {
    let _ = require_ok(request_json(
        endpoint,
        "DELETE",
        &format!("/v1/domain/ptys/{pty_id}/output/{lease_id}"),
        None,
    )?)?;
    Ok(())
}

fn mutate_domain_remote_host_session(
    endpoint: &KernelEndpoint,
    host_id: &str,
    session_id: &str,
    attached: bool,
) -> Result<KernelRemoteHostSessionMutation, String> {
    let path = if attached {
        "/v1/domain/remote-host-sessions/attach"
    } else {
        "/v1/domain/remote-host-sessions/detach"
    };
    let body = serde_json::json!({
        "host_id": host_id,
        "session_id": session_id,
    });
    let value = request_json(endpoint, "POST", path, Some(&body))?;
    decode_domain_snapshot(value)
}

/// Atomically validate and attach a session in the kernel-owned host domain.
pub fn attach_domain_remote_host_session(
    endpoint: &KernelEndpoint,
    host_id: &str,
    session_id: &str,
) -> Result<KernelRemoteHostSessionMutation, String> {
    mutate_domain_remote_host_session(endpoint, host_id, session_id, true)
}

/// Atomically validate and detach a session in the kernel-owned host domain.
pub fn detach_domain_remote_host_session(
    endpoint: &KernelEndpoint,
    host_id: &str,
    session_id: &str,
) -> Result<KernelRemoteHostSessionMutation, String> {
    mutate_domain_remote_host_session(endpoint, host_id, session_id, false)
}

pub fn kernel_host_requested() -> bool {
    std::env::args().nth(1).as_deref() == Some(KERNEL_HOST_ARG)
}

#[cfg(windows)]
pub fn is_process_alive(pid: u32) -> bool {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/NH"])
        .creation_flags(0x0800_0000)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains(&pid.to_string()))
        .unwrap_or(false)
}

#[cfg(not(windows))]
pub fn is_process_alive(pid: u32) -> bool {
    // kill(pid, 0) also succeeds for an exited child awaiting its parent's wait.
    #[cfg(target_os = "linux")]
    if let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) {
        if matches!(stat.rsplit_once(')').and_then(|(_, fields)| fields.split_whitespace().next()),
            Some("Z" | "X" | "x")) {
            return false;
        }
    }
    (unsafe { libc::kill(pid as libc::pid_t, 0) == 0 })
        || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

#[cfg(windows)]
pub fn terminate_process(pid: u32) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let output = std::process::Command::new("taskkill")
        .args(["/F", "/T", "/PID", &pid.to_string()])
        .creation_flags(0x0800_0000)
        .output()
        .map_err(|error| format!("terminate kernel process {pid}: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "terminate kernel process {pid}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

#[cfg(not(windows))]
pub fn terminate_process(pid: u32) -> Result<(), String> {
    let group = -(pid as libc::pid_t);
    if unsafe { libc::kill(group, libc::SIGKILL) } == 0 {
        Ok(())
    } else {
        let group_error = std::io::Error::last_os_error();
        if group_error.raw_os_error() == Some(libc::ESRCH) {
            if unsafe { libc::kill(pid as libc::pid_t, libc::SIGKILL) } == 0 {
                return Ok(());
            }
            let process_error = std::io::Error::last_os_error();
            if process_error.raw_os_error() == Some(libc::ESRCH) {
                return Ok(());
            }
            return Err(format!("terminate kernel process {pid}: {process_error}"));
        }
        Err(format!(
            "terminate kernel process group {pid}: {group_error}"
        ))
    }
}

pub fn health_ok(endpoint: &KernelEndpoint) -> bool {
    let hostport = format!("127.0.0.1:{}", endpoint.port);
    let Ok(mut stream) = TcpStream::connect(("127.0.0.1", endpoint.port)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(800)));
    let request =
        format!("GET /v1/health HTTP/1.1\r\nHost: {hostport}\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).is_ok() && {
        let mut body = String::new();
        stream.take(64 * 1024).read_to_string(&mut body).is_ok()
            && body
                .split_once("\r\n\r\n")
                .filter(|(headers, _)| headers.lines().next().and_then(|status| status.split_whitespace().nth(1)) == Some("200"))
                .and_then(|(_, json)| serde_json::from_str::<Value>(json).ok())
                .is_some_and(|health| {
                    health.get("ok").and_then(Value::as_bool) == Some(true)
                        && health.get("role").and_then(Value::as_str) == Some("ridge-kernel")
                        && health.get("protocolVersion").and_then(Value::as_u64)
                            == Some(KERNEL_PROTOCOL_VERSION)
                        && health.get("pid").and_then(Value::as_u64) == Some(u64::from(endpoint.pid))
                        && health.get("started_at_unix").and_then(Value::as_u64) == Some(endpoint.started_at_unix)
                })
    }
}

pub fn running_endpoint() -> Option<KernelEndpoint> {
    read_endpoint().filter(|endpoint| is_process_alive(endpoint.pid) && health_ok(endpoint))
}

fn configure_detached(command: &mut Command) {
    configure_detached_with_breakaway(command, false);
}

fn configure_detached_with_breakaway(command: &mut Command, breakaway: bool) {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NEW_PROCESS_GROUP | CREATE_BREAKAWAY_FROM_JOB |
        // CREATE_NO_WINDOW.  The breakaway flag is essential when the desktop
        // is launched under a Windows Job: force-killing Tauri must not reap
        // the kernel/Remote/WebRTC sidecars with it.
        const BASE_FLAGS: u32 = 0x0000_0008 | 0x0000_0200 | 0x0800_0000;
        const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
        let flags = if breakaway {
            BASE_FLAGS | CREATE_BREAKAWAY_FROM_JOB
        } else {
            BASE_FLAGS
        };
        command.creation_flags(flags);
    }
    #[cfg(not(windows))]
    unsafe {
        use std::os::unix::process::CommandExt;
        command.pre_exec(|| {
            if libc::setsid() == -1 {
                Err(std::io::Error::last_os_error())
            } else {
                Ok(())
            }
        });
    }
}

pub fn spawn_detached(binary: &Path, args: &[&str]) -> Result<(), String> {
    spawn_detached_with_pid(binary, args).map(|_| ())
}

/// Spawn a process outside the desktop process tree and return its PID.
///
/// Callers use the PID for liveness/diagnostic registries. On Unix a waiter
/// reaps the child after exit; dropping the desktop still leaves it detached.
pub fn spawn_detached_with_pid(binary: &Path, args: &[&str]) -> Result<u32, String> {
    spawn_detached_with_env(binary, args, &[])
}

/// Detached spawn with a small, explicit environment overlay.  Keeping this
/// beside the kernel launcher makes Windows process-tree flags identical for
/// the kernel, LAN host and cloud/WebRTC sidecars.
pub fn spawn_detached_with_env(
    binary: &Path,
    args: &[&str],
    envs: &[(&str, &str)],
) -> Result<u32, String> {
    let mut command = Command::new(binary);
    command.args(args);
    command.envs(envs.iter().copied());
    configure_detached_with_breakaway(&mut command, true);
    let child = match command.spawn() {
        Ok(child) => Ok(child),
        Err(error)
            if error.kind() == std::io::ErrorKind::PermissionDenied
                && (cfg!(test)
                    || std::env::var_os("RIDGE_TEST_ALLOW_NON_BREAKAWAY").is_some()) =>
        {
            // Constrained unit-test runners can reject
            // CREATE_BREAKAWAY_FROM_JOB even though the test only needs to
            // exercise cleanup. Keep this fallback test-only: production must
            // fail closed instead of claiming force-kill survival without a
            // real Job breakaway.
            let mut retry = Command::new(binary);
            retry.args(args);
            retry.envs(envs.iter().copied());
            configure_detached(&mut retry);
            retry
                .spawn()
                .map_err(|retry_error| format!("spawn detached process: {retry_error}"))
        }
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => Err(format!(
            "spawn detached process requires CREATE_BREAKAWAY_FROM_JOB for force-kill survival: {error}"
        )),
        Err(error) => Err(format!("spawn detached process: {error}")),
    }?;
    let pid = child.id();
    #[cfg(unix)]
    thread::spawn(move || {
        let mut child = child;
        let _ = child.wait();
    });
    Ok(pid)
}

pub fn wait_for_running(timeout: Duration) -> Option<KernelEndpoint> {
    let start = std::time::Instant::now();
    while start.elapsed() < timeout {
        if let Some(endpoint) = running_endpoint() {
            return Some(endpoint);
        }
        std::thread::sleep(Duration::from_millis(80));
    }
    None
}

fn wait_for_exit(pid: u32, timeout: Duration) -> bool {
    let start = std::time::Instant::now();
    while start.elapsed() < timeout {
        if !is_process_alive(pid) {
            return true;
        }
        thread::sleep(Duration::from_millis(50));
    }
    !is_process_alive(pid)
}

/// Graceful control-plane shutdown followed by bounded process-tree force.
/// Registry cleanup happens only after the operating system proves death.
pub fn shutdown_endpoint(endpoint: &KernelEndpoint, timeout: Duration) -> Result<(), String> {
    shutdown_endpoint_with(endpoint, timeout, clear_registry)
}

fn shutdown_endpoint_with(
    endpoint: &KernelEndpoint,
    timeout: Duration,
    cleanup: impl FnOnce(u32),
) -> Result<(), String> {
    if !is_process_alive(endpoint.pid) {
        cleanup(endpoint.pid);
        return Ok(());
    }

    let graceful = request_json(endpoint, "POST", "/v1/shutdown", None).is_ok();
    if graceful && wait_for_exit(endpoint.pid, timeout) {
        cleanup(endpoint.pid);
        return Ok(());
    }

    terminate_process(endpoint.pid)?;
    if !wait_for_exit(endpoint.pid, timeout) {
        return Err(format!(
            "kernel process {} did not exit within {}ms after process-tree termination",
            endpoint.pid,
            timeout.as_millis()
        ));
    }
    cleanup(endpoint.pid);
    Ok(())
}

/// Bounded authenticated JSON request for shell adapters. No retry: callers own
/// their projection policy and must not create duplicate control-plane writes.
pub fn request_json(
    endpoint: &KernelEndpoint,
    method: &str,
    path: &str,
    body: Option<&Value>,
) -> Result<Value, String> {
    let hostport = format!("127.0.0.1:{}", endpoint.port);
    let mut stream = TcpStream::connect(("127.0.0.1", endpoint.port))
        .map_err(|error| format!("connect kernel: {error}"))?;
    let read_timeout = match body
        .filter(|_| path == "/v1/domain/commands")
        .and_then(|request| request["method"].as_str())
    {
        Some("request_gateway_approval" | "submit_gateway_input") => 135_000,
        Some(method) if method == "load_terminal_font_faces" || method.starts_with("lsp_") => {
            35_000
        }
        _ => KERNEL_REQUEST_TIMEOUT_MS,
    };
    stream
        .set_read_timeout(Some(Duration::from_millis(read_timeout)))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(Duration::from_millis(KERNEL_REQUEST_TIMEOUT_MS)))
        .map_err(|e| e.to_string())?;
    let payload = body
        .map(serde_json::to_string)
        .transpose()
        .map_err(|e| e.to_string())?
        .unwrap_or_default();
    let content_type = if body.is_some() {
        "Content-Type: application/json\r\n"
    } else {
        ""
    };
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: {hostport}\r\nConnection: close\r\nx-ridge-kernel-token: {}\r\nx-ridge-token: {}\r\n{content_type}Content-Length: {}\r\n\r\n{payload}",
        endpoint.token, endpoint.token, payload.len(),
    );
    stream
        .write_all(request.as_bytes())
        .map_err(|e| format!("write kernel: {e}"))?;
    let maximum = if path == "/v1/domain/commands" {
        match body.and_then(|request| request["method"].as_str()) {
            Some("read_terminal_font_face_chunk") =>
                ((ridge_core::terminal_font::MAX_FONT_CHUNK_BYTES + 2) / 3) * 4 + 8192,
            // JSON control escapes cost up to six bytes per source byte;
            // lossy UTF-8 replacement costs at most three. Keep other RPCs bounded.
            Some("read_file_for_editor") => ridge_core::fs::commands::EDITOR_MAX_BYTES as usize * 6 + 8192,
            _ => MAX_KERNEL_RESPONSE_BYTES,
        }
    } else { MAX_KERNEL_RESPONSE_BYTES };
    let (head, body) = read_http_response_bounded(&mut stream, maximum)?;
    if !head.starts_with("HTTP/1.1 200") {
        return Err(format!(
            "kernel HTTP response: {}",
            head.lines().next().unwrap_or("unknown")
        ));
    }
    let body = std::str::from_utf8(&body).map_err(|e| format!("parse kernel JSON: {e}"))?;
    serde_json::from_str(body).map_err(|e| format!("parse kernel JSON: {e}"))
}

const MAX_KERNEL_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
const MAX_KERNEL_HEADER_BYTES: usize = 64 * 1024;

fn read_http_response(stream: &mut TcpStream) -> Result<(String, Vec<u8>), String> {
    read_http_response_bounded(stream, MAX_KERNEL_RESPONSE_BYTES)
}
fn read_http_response_bounded(stream: &mut TcpStream, maximum: usize) -> Result<(String, Vec<u8>), String> {
    let mut raw = Vec::with_capacity(4096);
    let header_end = loop {
        let mut chunk = [0_u8; 4096];
        let read = stream
            .read(&mut chunk)
            .map_err(|e| format!("read kernel: {e}"))?;
        if read == 0 {
            return Err("malformed kernel response".to_string());
        }
        raw.extend_from_slice(&chunk[..read]);
        if let Some(position) = raw.windows(4).position(|window| window == b"\r\n\r\n") {
            break position;
        }
        if raw.len() > MAX_KERNEL_HEADER_BYTES {
            return Err("kernel response headers too large".to_string());
        }
    };

    let head = String::from_utf8(raw[..header_end].to_vec())
        .map_err(|e| format!("read kernel headers: {e}"))?;
    let content_length = head.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.trim()
            .eq_ignore_ascii_case("content-length")
            .then(|| value.trim().parse::<usize>().ok())
            .flatten()
    });
    let mut body = raw[header_end + 4..].to_vec();

    if let Some(content_length) = content_length {
        if content_length > maximum {
            return Err("kernel response body too large".to_string());
        }
        body.truncate(content_length);
        while body.len() < content_length {
            let remaining = content_length - body.len();
            let mut chunk = vec![0_u8; remaining.min(8192)];
            let read = stream
                .read(&mut chunk)
                .map_err(|e| format!("read kernel: {e}"))?;
            if read == 0 {
                return Err("kernel response body truncated".to_string());
            }
            body.extend_from_slice(&chunk[..read]);
        }
    } else {
        if body.len() > maximum {
            return Err("kernel response body too large".to_string());
        }
        stream
            .take((maximum - body.len()) as u64)
            .read_to_end(&mut body)
            .map_err(|e| format!("read kernel: {e}"))?;
    }

    Ok((head, body))
}

#[cfg(test)]
mod tests {
    #[test]
    fn font_manifest_can_finish_after_the_ordinary_command_read_deadline() {
        for (method, should_finish) in
            [("get_current_project", false), ("load_terminal_font_faces", true)]
        {
            let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
            let port = listener.local_addr().unwrap().port();
            let server = std::thread::spawn(move || {
                let (mut socket, _) = listener.accept().unwrap();
                let mut request = std::io::BufReader::new(socket.try_clone().unwrap());
                let mut length = 0;
                loop {
                    let mut line = String::new();
                    std::io::BufRead::read_line(&mut request, &mut line).unwrap();
                    if line == "\r\n" {
                        break;
                    }
                    if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        length = value.trim().parse::<usize>().unwrap();
                    }
                }
                let mut body = vec![0; length];
                std::io::Read::read_exact(&mut request, &mut body).unwrap();
                assert_eq!(serde_json::from_slice::<Value>(&body).unwrap()["method"], method);
                std::thread::sleep(Duration::from_millis(KERNEL_REQUEST_TIMEOUT_MS + 1_000));
                let reply = r#"{"ok":true,"value":[]}"#;
                let _ = write!(
                    socket,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                    reply.len()
                );
            });
            let endpoint = KernelEndpoint {
                pid: std::process::id(),
                port,
                token: "owned-font-deadline".into(),
                started_at_unix: 1,
            };
            let reply = request_json(
                &endpoint,
                "POST",
                "/v1/domain/commands",
                Some(&json!({"method":method,"args":{}})),
            );
            assert_eq!(reply.is_ok(), should_finish, "{method}: {reply:?}");
            server.join().unwrap();
        }
    }
    #[test]
    fn output_poll_clamps_requested_batch_to_the_service_admission_limit(){
        let listener=std::net::TcpListener::bind(("127.0.0.1",0)).unwrap();let port=listener.local_addr().unwrap().port();
        let server=std::thread::spawn(move||{
            let (mut socket,_)=listener.accept().unwrap();let mut bytes=[0;4096];let count=socket.read(&mut bytes).unwrap();
            let request=String::from_utf8_lossy(&bytes[..count]);
            assert!(request.contains(&format!("max_frames={}",crate::domain::MAX_OUTPUT_POLL_FRAMES)));
            let body=r#"{"ok":true,"kind":"timeout"}"#;
            write!(socket,"HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
        });
        let endpoint=KernelEndpoint{pid:std::process::id(),port,token:"owned-poll-fixture".into(),started_at_unix:1};
        assert_eq!(poll_domain_pty_output(&endpoint,uuid::Uuid::new_v4(),uuid::Uuid::new_v4(),100,128).unwrap(),KernelPtyOutput::Timeout);
        server.join().unwrap();
    }
    #[test]
    fn system_ca_loading_errors_and_invalid_certificates_fail_closed(){
        let missing=std::env::temp_dir().join(format!("ridge-missing-ca-{}",uuid::Uuid::new_v4()));
        let native=rustls_native_certs::load_certs_from_paths(Some(&missing),None);
        assert!(!native.errors.is_empty());
        assert!(super::lan_tls_config_from_native(native).is_err());
        let mut invalid=rustls_native_certs::CertificateResult::default();
        invalid.certs.push(vec![0,1,2].into());
        assert!(super::lan_tls_config_from_native(invalid).is_err());
    }
    #[test]
    fn actual_system_certificate_store_builds_a_verified_client(){
        super::lan_tls_config().expect("platform certificate store must remain readable");
    }
    use super::*;
    use serde_json::json;
    use std::fs;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    const TREE_HELPER: &str = "client::tests::detached_process_tree_helper";

    fn health_probe(body: Value, status: &'static str) -> bool {
        let body = body.to_string();
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0_u8; 1024];
            let _ = stream.read(&mut request);
            let response = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(response.as_bytes()).unwrap();
        });
        let healthy = health_ok(&KernelEndpoint {
            pid: std::process::id(),
            port,
            token: "unused".into(),
            started_at_unix: 1,
        });
        server.join().unwrap();
        healthy
    }

    #[test]
    fn health_requires_matching_kernel_protocol() {
        let mut health = json!({"ok":true,"role":"ridge-kernel","protocolVersion":1,
            "pid":std::process::id(),"started_at_unix":1});
        assert!(health_probe(health.clone(), "200 OK"));
        assert!(!health_probe(health.clone(), "503 Service Unavailable"));
        health["protocolVersion"] = json!(2);
        assert!(!health_probe(health.clone(), "200 OK"));
        health.as_object_mut().unwrap().remove("protocolVersion");
        assert!(!health_probe(health, "200 OK"));
    }

    #[test]
    fn health_rejects_reused_pid_and_another_kernel_generation() {
        let mut health = json!({"ok":true,"role":"ridge-kernel","protocolVersion":1,
            "pid":std::process::id(),"started_at_unix":1});
        health["pid"] = json!(u32::MAX);
        assert!(!health_probe(health.clone(), "200 OK"));
        health["pid"] = json!(std::process::id());
        health["started_at_unix"] = json!(2);
        assert!(!health_probe(health.clone(), "200 OK"));
        health.as_object_mut().unwrap().remove("started_at_unix");
        assert!(!health_probe(health, "200 OK"));
    }

    fn request_probe(status: &'static str, body: &'static str) -> Result<Value, String> {
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0_u8; 2048];
            let _ = stream.read(&mut request);
            let response = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(response.as_bytes()).unwrap();
        });
        let result = request_json(
            &KernelEndpoint {
                pid: std::process::id(),
                port,
                token: "request-probe-token".into(),
                started_at_unix: 1,
            },
            "GET",
            "/v1/domain/agents",
            None,
        );
        server.join().unwrap();
        result
    }

    #[test]
    fn request_json_fails_closed_on_http_status_and_malformed_json() {
        let unauthorized = request_probe("401 Unauthorized", r#"{"ok":false}"#).unwrap_err();
        assert!(unauthorized.contains("HTTP response: HTTP/1.1 401 Unauthorized"));

        let malformed = request_probe("200 OK", "not-json").unwrap_err();
        assert!(malformed.starts_with("parse kernel JSON:"));
    }

    #[test]
    fn request_json_reads_content_length_before_keep_alive_eof() {
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0_u8; 2048];
            let _ = stream.read(&mut request);
            let body = r#"{"ok":true}"#;
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: keep-alive\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(response.as_bytes()).unwrap();
            thread::sleep(Duration::from_secs(1));
        });

        let started = std::time::Instant::now();
        let result = request_json(
            &KernelEndpoint {
                pid: std::process::id(),
                port,
                token: "request-probe-token".into(),
                started_at_unix: 1,
            },
            "GET",
            "/v1/domain/agents",
            None,
        )
        .unwrap();

        assert_eq!(result["ok"], true);
        assert!(started.elapsed() < Duration::from_millis(800));
        server.join().unwrap();
    }

    #[test]
    fn domain_read_contract_decodes_identity_without_shell_decorations() {
        let workspaces: KernelWorkspaceSnapshot = decode_domain_snapshot(json!({
            "ok": true,
            "source": "ridge-kernel",
            "active": "workspace-a",
            "workspaces": ["workspace-a", "workspace-b"],
        }))
        .unwrap();
        assert_eq!(workspaces.active.as_deref(), Some("workspace-a"));
        assert_eq!(workspaces.workspaces, ["workspace-a", "workspace-b"]);

        let roster: KernelAgentRosterSnapshot = decode_domain_snapshot(json!({
            "ok": true,
            "source": "ridge-kernel",
            "leader_id": "codex-1",
            "roster": [{
                "id": "codex-1",
                "name": "Codex",
                "pane_id": 7,
                "role": "Worker",
                "status": "Idle",
                "capability": "Skilled"
            }],
            "agent_identities": [{
                "agent_id": "kernel:pty-1",
                "session_id": "session-1",
                "workspace_id": "workspace-a",
                "pane_id": "7",
                "cwd": "C:/repo",
                "executable": "agent.exe",
                "argv": ["--worker"],
                "generation": 2,
                "lease": "lease-1",
                "lifecycle": "Online",
                "online": true,
                "last_seen_unix_ms": 10,
                "capabilities": ["messages"]
            }]
        }))
        .unwrap();
        assert_eq!(roster.leader_id.as_deref(), Some("codex-1"));
        assert_eq!(roster.roster[0].id, "codex-1");
        assert_eq!(roster.roster[0].pane_id, 7);
        assert_eq!(roster.agent_identities[0].agent_id, "kernel:pty-1");
        assert_eq!(roster.agent_identities[0].generation, 2);

        let hosts: KernelRemoteHostsSnapshot = decode_domain_snapshot(json!({
            "ok": true,
            "source": "ridge-kernel",
            "hosts": [{
                "id": "host-a",
                "kind": "remote",
                "label": "A",
                "addr": "127.0.0.1:9900",
                "status": "connected",
                "detail": "live",
                "sessions": []
            }]
        }))
        .unwrap();
        assert_eq!(hosts.hosts[0].id, "host-a");
        assert_eq!(hosts.hosts[0].kind, ridge_core::remote::HostKind::Remote);

        let mutation: KernelRemoteHostSessionMutation = decode_domain_snapshot(json!({
            "ok": true,
            "source": "ridge-kernel",
            "host_id": "host-a",
            "session_id": "session-a",
            "attached": true,
        }))
        .unwrap();
        assert_eq!(mutation.host_id, "host-a");
        assert_eq!(mutation.session_id, "session-a");
        assert!(mutation.attached);
    }

    #[test]
    fn domain_read_contract_rejects_error_and_non_kernel_sources() {
        let error = decode_domain_snapshot::<KernelWorkspaceSnapshot>(json!({
            "ok": false,
            "source": "ridge-kernel",
            "error": "not ready"
        }))
        .unwrap_err();
        assert_eq!(error, "not ready");

        let source = decode_domain_snapshot::<KernelWorkspaceSnapshot>(json!({
            "ok": true,
            "source": "tauri",
            "active": null,
            "workspaces": []
        }))
        .unwrap_err();
        assert_eq!(source, "kernel domain response has unexpected source");
    }

    #[test]
    fn domain_git_status_contract_preserves_non_git_and_status_shape() {
        assert!(decode_domain_git_status(json!({
            "ok": true,
            "source": "ridge-kernel",
            "is_repo": false,
            "path": "C:/tmp"
        }))
        .unwrap()
        .is_none());

        let status = decode_domain_git_status(json!({
            "ok": true,
            "source": "ridge-kernel",
            "is_repo": true,
            "path": "C:/repo",
            "status": {
                "repo_root": "C:/repo",
                "is_git_repo": true,
                "current_branch": "main",
                "ahead": 1,
                "behind": 2,
                "staged": [],
                "changes": [],
                "untracked": [],
                "has_upstream": true
            }
        }))
        .unwrap()
        .unwrap();
        assert_eq!(status.repo_root, "C:/repo");
        assert_eq!(status.current_branch.as_deref(), Some("main"));
        assert_eq!(status.ahead, 1);
        assert_eq!(status.behind, 2);
        assert!(status.has_upstream);

        assert!(decode_domain_git_status(json!({
            "ok": true,
            "source": "tauri",
            "is_repo": true
        }))
        .is_err());
    }

    #[test]
    fn domain_git_status_query_component_is_url_encoded() {
        assert_eq!(
            encode_query_component(r"C:\work dir?x#1"),
            "C%3A%5Cwork%20dir%3Fx%231"
        );
        assert_eq!(
            git_status_path(r"C:\work dir?x#1", true),
            "/v1/domain/git/status?path=C%3A%5Cwork%20dir%3Fx%231&fast=1"
        );
    }

    #[test]
    fn domain_git_stashes_contract_preserves_non_git_and_entries() {
        assert!(decode_domain_git_stashes(json!({
            "ok": true,
            "source": "ridge-kernel",
            "is_repo": false,
            "stashes": []
        }))
        .unwrap()
        .is_none());

        let stashes = decode_domain_git_stashes(json!({
            "ok": true,
            "source": "ridge-kernel",
            "is_repo": true,
            "stashes": [{"reference": "stash@{0}", "message": "wip"}]
        }))
        .unwrap()
        .unwrap();
        assert_eq!(
            stashes,
            vec![StashEntry {
                reference: "stash@{0}".to_string(),
                message: "wip".to_string(),
            }]
        );
        assert!(decode_domain_git_stashes(json!({
            "ok": true,
            "source": "tauri",
            "is_repo": true,
            "stashes": []
        }))
        .is_err());
    }

    #[test]
    fn domain_git_branches_contract_preserves_non_git_and_branch_shape() {
        assert!(decode_domain_git_branches(json!({
            "ok": true,
            "source": "ridge-kernel",
            "is_repo": false,
            "branches": []
        }))
        .unwrap()
        .is_none());

        let branches = decode_domain_git_branches(json!({
            "ok": true,
            "source": "ridge-kernel",
            "is_repo": true,
            "branches": [{
                "name": "main",
                "is_current": true,
                "is_remote": false,
                "upstream": "origin/main"
            }]
        }))
        .unwrap()
        .unwrap();
        assert_eq!(branches.len(), 1);
        assert_eq!(branches[0].name, "main");
        assert!(branches[0].is_current);
        assert_eq!(branches[0].upstream.as_deref(), Some("origin/main"));

        assert!(decode_domain_git_branches(json!({
            "ok": true,
            "source": "tauri",
            "is_repo": true,
            "branches": []
        }))
        .is_err());
    }

    #[test]
    fn domain_git_diff_summary_contract_preserves_non_git_and_counts() {
        assert!(decode_domain_git_diff_summary(json!({
            "ok": true,
            "source": "ridge-kernel",
            "is_repo": false,
            "summary": {"added": 0, "removed": 0}
        }))
        .unwrap()
        .is_none());

        let summary = decode_domain_git_diff_summary(json!({
            "ok": true,
            "source": "ridge-kernel",
            "is_repo": true,
            "summary": {"added": 12, "removed": 4}
        }))
        .unwrap()
        .unwrap();
        assert_eq!(
            summary,
            GitDiffSummary {
                added: 12,
                removed: 4
            }
        );

        assert!(decode_domain_git_diff_summary(json!({
            "ok": true,
            "source": "tauri",
            "is_repo": true,
            "summary": {"added": 1, "removed": 1}
        }))
        .is_err());
    }

    #[test]
    fn domain_git_mutation_contract_requires_kernel_source() {
        let response = decode_domain_git_mutation(json!({
            "ok": true,
            "source": "ridge-kernel",
            "is_repo": true,
            "output": null
        }))
        .unwrap();
        assert_eq!(response["ok"], true);
        assert!(decode_domain_git_mutation(json!({
            "ok": true,
            "source": "tauri"
        }))
        .is_err());
        assert!(decode_domain_git_mutation(json!({
            "ok": false,
            "source": "ridge-kernel",
            "error": "Not a git repo"
        }))
        .is_err());
    }

    #[test]
    fn domain_git_read_contract_requires_kernel_source_and_preserves_non_git() {
        assert!(decode_domain_git_read::<GitRepoInfo>(json!({
            "ok": true,
            "source": "ridge-kernel",
            "is_repo": false,
            "value": null,
        }))
        .unwrap()
        .is_none());

        let info = decode_domain_git_read::<GitRepoInfo>(json!({
            "ok": true,
            "source": "ridge-kernel",
            "is_repo": true,
            "value": {
                "is_git_repo": true,
                "current_branch": "main",
                "branches": [],
                "commits": [],
                "diff": {"files": [], "total_additions": 0, "total_deletions": 0, "is_git_repo": true}
            }
        }))
        .unwrap()
        .unwrap();
        assert!(info.is_git_repo);
        assert_eq!(info.current_branch.as_deref(), Some("main"));

        assert!(decode_domain_git_read::<GitRepoInfo>(json!({
            "ok": true,
            "source": "tauri",
            "is_repo": true,
            "value": {}
        }))
        .is_err());
    }

    #[test]
    fn convergence_report_separates_exact_sets_and_sorts_mismatches() {
        let report = build_domain_convergence_report(
            &["workspace-b".into(), "workspace-a".into()],
            &["workspace-a".into(), "workspace-c".into()],
            &["agent-b".into(), "agent-a".into()],
            &["agent-a".into(), "agent-c".into()],
            &[DomainIdentityMismatch {
                scope: "agent".into(),
                key: "pane:7".into(),
                kernel_id: "agent-b".into(),
                shell_id: "agent-c".into(),
            }],
        )
        .unwrap();
        assert_eq!(
            report.workspaces.intersection,
            vec!["workspace-a".to_string()]
        );
        assert_eq!(
            report.workspaces.only_kernel,
            vec!["workspace-b".to_string()]
        );
        assert_eq!(
            report.workspaces.only_shell,
            vec!["workspace-c".to_string()]
        );
        assert_eq!(report.agents.intersection, vec!["agent-a".to_string()]);
        assert_eq!(report.identity_mismatches[0].key, "pane:7");
        assert_eq!(
            serde_json::to_value(&report).unwrap()["workspaces"]["onlyKernel"],
            json!(["workspace-b"])
        );
    }

    #[test]
    fn convergence_report_fails_visible_on_duplicate_or_invalid_identity() {
        let duplicate = build_domain_convergence_report(
            &["workspace-a".into(), "workspace-a".into()],
            &[],
            &[],
            &[],
            &[],
        )
        .unwrap_err();
        assert!(duplicate.contains("duplicate identity"));

        let empty_mismatch = build_domain_convergence_report(
            &[],
            &[],
            &[],
            &[],
            &[DomainIdentityMismatch {
                scope: "agent".into(),
                key: "pane:7".into(),
                kernel_id: "".into(),
                shell_id: "agent-c".into(),
            }],
        )
        .unwrap_err();
        assert_eq!(empty_mismatch, "identity mismatch contains an empty field");
    }

    #[test]
    fn detached_process_tree_helper() {
        match std::env::var("RIDGE_KERNEL_TREE_HELPER").ok().as_deref() {
            Some("parent") => {
                let pid_path = std::env::var_os("RIDGE_KERNEL_TREE_PID_PATH").unwrap();
                let mut grandchild = Command::new(std::env::current_exe().unwrap())
                    .args(["--exact", TREE_HELPER, "--nocapture"])
                    .env("RIDGE_KERNEL_TREE_HELPER", "grandchild")
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .unwrap();
                fs::write(pid_path, grandchild.id().to_string()).unwrap();
                loop {
                    thread::sleep(Duration::from_secs(30));
                    let _ = grandchild.try_wait();
                }
            }
            Some("grandchild") => loop {
                thread::sleep(Duration::from_secs(30));
            },
            _ => {}
        }
    }

    #[test]
    fn shutdown_kills_detached_process_tree_before_cleanup() {
        let pid_path = std::env::temp_dir().join(format!(
            "ridge-kernel-tree-{}-{}.pid",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args(["--exact", TREE_HELPER, "--nocapture"])
            .env("RIDGE_KERNEL_TREE_HELPER", "parent")
            .env("RIDGE_KERNEL_TREE_PID_PATH", &pid_path);
        configure_detached(&mut command);
        let mut parent = command.spawn().unwrap();

        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while !pid_path.exists() && std::time::Instant::now() < deadline {
            thread::sleep(Duration::from_millis(25));
        }
        let grandchild_pid: u32 = fs::read_to_string(&pid_path)
            .expect("grandchild pid")
            .trim()
            .parse()
            .unwrap();
        let endpoint = KernelEndpoint {
            pid: parent.id(),
            port: 9,
            token: "unreachable-test-token".into(),
            started_at_unix: 1,
        };
        let cleaned = Arc::new(AtomicBool::new(false));
        let cleaned_for_callback = Arc::clone(&cleaned);
        shutdown_endpoint_with(&endpoint, Duration::from_secs(3), move |pid| {
            assert!(!is_process_alive(pid), "cleanup ran before parent death");
            cleaned_for_callback.store(true, Ordering::Release);
        })
        .unwrap();
        let _ = parent.wait();

        let deadline = std::time::Instant::now() + Duration::from_secs(3);
        while is_process_alive(grandchild_pid) && std::time::Instant::now() < deadline {
            thread::sleep(Duration::from_millis(25));
        }
        assert!(cleaned.load(Ordering::Acquire));
        assert!(
            !is_process_alive(grandchild_pid),
            "grandchild survived tree kill"
        );
        let _ = fs::remove_file(pid_path);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn liveness_distinguishes_stopped_and_unreaped_children_without_taking_wait_status() {
        fn wait_state(pid: u32, state: &str) -> bool {
            let deadline = std::time::Instant::now() + Duration::from_secs(3);
            while std::time::Instant::now() < deadline {
                if fs::read_to_string(format!("/proc/{pid}/status")).is_ok_and(|text|
                    text.lines().any(|line| line.starts_with(&format!("State:\t{state}")))) {
                    return true;
                }
                thread::sleep(Duration::from_millis(10));
            }
            false
        }
        let mut child = Command::new("/bin/sh").args(["-c", "kill -STOP $$; exit 7"]).spawn().unwrap();
        let pid = child.id();
        let stopped = wait_state(pid, "T");
        let stopped_alive = is_process_alive(pid);
        unsafe { libc::kill(pid as libc::pid_t, libc::SIGCONT); }
        let zombie = wait_state(pid, "Z");
        let pid_exists = unsafe { libc::kill(pid as libc::pid_t, 0) == 0 };
        let zombie_alive = is_process_alive(pid);
        if !zombie { let _ = child.kill(); }
        let exit = child.wait().unwrap();
        assert!(stopped && stopped_alive, "stopped children still execute when resumed");
        assert!(zombie && pid_exists, "the regression must inspect a real unreaped child");
        assert!(!zombie_alive, "an exited child must not block shutdown");
        assert_eq!(exit.code(), Some(7), "liveness must preserve the owner's wait status");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn detached_launcher_reaps_its_exited_child() {
        let pid = spawn_detached_with_pid(Path::new("/bin/sh"), &["-c", "exit 0"]).unwrap();
        let entry = std::path::PathBuf::from(format!("/proc/{pid}"));
        let deadline = std::time::Instant::now() + Duration::from_secs(3);
        while entry.exists() && std::time::Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        assert!(!entry.exists(), "owned detached child must not remain a zombie");
    }
    #[test]
    fn font_chunk_json_uses_its_encoded_bound_without_raising_general_limit() {
        fn exchange(command:&str,payload_bytes:usize)->Result<Value,String> {
            let listener=std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let port=listener.local_addr().unwrap().port();
            let server=std::thread::spawn(move ||{
                let (mut stream,_)=listener.accept().unwrap();
                let mut request=[0u8;4096];let _=stream.read(&mut request);
                let body=json!({"ok":true,"value":{"dataBase64":"a".repeat(payload_bytes)}}).to_string();
                let _=write!(stream,"HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",body.len(),body);
            });
            let endpoint=KernelEndpoint {pid:std::process::id(),port,token:"owned-font-bound".into(),started_at_unix:0};
            let result=request_json(&endpoint,"POST","/v1/domain/commands",Some(&json!({"method":command})));
            server.join().unwrap();result
        }
        let encoded=((ridge_core::terminal_font::MAX_FONT_CHUNK_BYTES+2)/3)*4;
        assert!(exchange("read_terminal_font_face_chunk",encoded).is_ok());
        assert!(exchange("read_file",encoded).unwrap_err().contains("body too large"));
        assert!(exchange("read_terminal_font_face_chunk",encoded+16384).unwrap_err().contains("body too large"));
    }

}
