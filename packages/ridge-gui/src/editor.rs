//! Editor slice 1 (CHG-151): open / edit / dirty tracking / conditional save
//! through the kernel fs command surface (the same chain the CLI and remote
//! use). Reads and saves run on one-shot background threads — the GUI never
//! blocks on I/O. Conflict-safe saving: `write_file_if_unchanged` verifies a
//! SHA-256 precondition, so a file changed under the editor produces an
//! explicit `FILE_CONFLICT` error that surfaces to the user, never a silent
//! overwrite. Binary files are flagged and refused for editing.

use std::sync::mpsc::{channel, Receiver};

use ridge_kernel::client;
use ridge_kernel::registry::KernelEndpoint;
use serde_json::{json, Value};
use sha2::Digest;

#[derive(Clone, Debug)]
pub struct EditorDoc {
    pub path: String,
    pub content: String,
    /// SHA-256 (hex) of the content as read; the save precondition.
    pub base_sha: String,
    pub is_binary: bool,
}

#[derive(Debug)]
pub enum EditorReply {
    Opened(EditorDoc),
    Saved { path: String },
    Failed { error: String },
}

pub struct EditorService {
    endpoint: KernelEndpoint,
    rx: Option<Receiver<EditorReply>>,
}

pub fn sha256_hex(content: &str) -> String {
    format!("{:x}", sha2::Sha256::digest(content.as_bytes()))
}

fn command(endpoint: &KernelEndpoint, method: &str, args: Value) -> Result<Value, String> {
    let request = json!({
        "method": method,
        "args": args,
        "native": true,
        "roots": [],
        "connectionId": uuid::Uuid::new_v4(),
    });
    let response =
        client::request_json(endpoint, "POST", "/v1/domain/commands", Some(&request))
            .map_err(|error| error.to_string())?;
    if response.get("ok").and_then(|value| value.as_bool()) == Some(true) {
        Ok(response.get("value").cloned().unwrap_or(response))
    } else {
        let error = response
            .get("error")
            .map(|error| error.to_string())
            .unwrap_or_else(|| response.to_string());
        Err(error)
    }
}

impl EditorService {
    pub fn new(endpoint: KernelEndpoint) -> Self {
        Self {
            endpoint,
            rx: None,
        }
    }

    /// Background open via `read_file_for_editor`.
    pub fn open(&mut self, path: String) {
        let endpoint = self.endpoint.clone();
        let (tx, rx) = channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let reply = match command(&endpoint, "read_file_for_editor", json!({"path": path})) {
                Ok(value) => {
                    let content = value
                        .get("content")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string();
                    let is_binary = value
                        .get("is_binary")
                        .or_else(|| value.get("isBinary"))
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    EditorReply::Opened(EditorDoc {
                        path,
                        base_sha: sha256_hex(&content),
                        content,
                        is_binary,
                    })
                }
                Err(error) => EditorReply::Failed { error },
            };
            let _ = tx.send(reply);
        });
    }

    /// Background conditional save: the SHA-256 of the content we opened is
    /// the precondition; a concurrent external edit yields FILE_CONFLICT.
    pub fn save(&mut self, path: String, content: String, base_sha: String) {
        let endpoint = self.endpoint.clone();
        let (tx, rx) = channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let reply = match command(
                &endpoint,
                "write_file_if_unchanged",
                json!({"path": path, "content": content, "expectedHash": base_sha}),
            ) {
                Ok(_) => EditorReply::Saved { path },
                Err(error) => EditorReply::Failed { error },
            };
            let _ = tx.send(reply);
        });
    }

    /// Non-blocking drain of the newest reply.
    pub fn poll(&mut self) -> Option<EditorReply> {
        let mut latest = None;
        if let Some(rx) = &self.rx {
            while let Ok(reply) = rx.try_recv() {
                latest = Some(reply);
            }
        }
        latest
    }
}

/// Editor body widget: monospace multi-line text with dirty tracking.
pub fn draw_editor_body(
    ui: &mut eframe::egui::Ui,
    doc: &mut EditorDoc,
) -> eframe::egui::Response {
    ui.add(
        eframe::egui::TextEdit::multiline(&mut doc.content)
            .font(eframe::egui::TextStyle::Monospace)
            .code_editor()
            .desired_rows(28)
            .lock_focus(true),
    )
}
