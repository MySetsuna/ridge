//! ridge-cloud access (CHG-202): the account + devices slice over the
//! kernel's `cloud_http` proxy (the old apiClient contract, allowlisted
//! to the cloud domain). Login / me / check-in / devices are real; the
//! WebRTC session layer (ensure_online) lands next round. Tokens live
//! outside the repo in the app data dir — never in source.

use std::sync::mpsc::{channel, Receiver};

use eframe::egui;
use serde_json::{json, Value};

use ridge_kernel::registry::KernelEndpoint;

use crate::i18n::t;

/// The cloud API root (contract §4: everything hangs off the main domain).
pub const API_BASE: &str = "https://9527127.xyz/api/v1";

/// A cloud device row (the old DeviceDto).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CloudDevice {
    pub id: String,
    pub name: String,
    pub online: bool,
}

/// The cloud session state (the old CloudAuthState, honest subset).
#[derive(Default)]
pub struct CloudState {
    pub token: Option<String>,
    pub account: Option<String>,
    pub email: String,
    pub password: String,
    pub devices: Vec<CloudDevice>,
    pub status: Option<String>,
}

/// One `cloud_http` request body (the kernel's `Request` shape —
/// `deny_unknown_fields`, `body` is a raw string).
pub fn cloud_http_args(method: &str, path: &str, token: Option<&str>, body: Option<Value>) -> Value {
    let mut headers = serde_json::Map::new();
    headers.insert("accept".to_string(), json!("application/json"));
    if let Some(token) = token {
        headers.insert("authorization".to_string(), json!(format!("Bearer {token}")));
    }
    if body.is_some() {
        headers.insert("content-type".to_string(), json!("application/json"));
    }
    json!({
        "method": method,
        "url": format!("{API_BASE}{path}"),
        "headers": Value::Object(headers),
        "body": body.map(|value| value.to_string()),
    })
}

pub fn login_request(email: &str, password: &str) -> Value {
    cloud_http_args(
        "POST",
        "/auth/login",
        None,
        Some(json!({ "email": email, "password": password })),
    )
}

pub fn me_request(token: &str) -> Value {
    cloud_http_args("GET", "/me", Some(token), None)
}

pub fn checkin_request(token: &str) -> Value {
    cloud_http_args("POST", "/me/checkin", Some(token), None)
}

pub fn devices_request(token: &str) -> Value {
    cloud_http_args("GET", "/devices", Some(token), None)
}

/// Parse an auth payload: `(token, account)` from `{token, user}`.
pub fn parse_auth(body: &str) -> Result<(String, String), String> {
    let value: Value = serde_json::from_str(body).map_err(|error| error.to_string())?;
    let token = value
        .get("token")
        .and_then(Value::as_str)
        .ok_or("cloud auth: missing token")?
        .to_string();
    let account = value
        .pointer("/user/email")
        .or_else(|| value.pointer("/user/username"))
        .or_else(|| value.pointer("/user/name"))
        .and_then(Value::as_str)
        .unwrap_or("ridge-cloud")
        .to_string();
    Ok((token, account))
}

/// Parse the device list: `{user: {devices: [...]}}` or a bare array.
pub fn parse_devices(body: &str) -> Vec<CloudDevice> {
    let Ok(value) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let list = value
        .get("devices")
        .or_else(|| value.pointer("/user/devices"))
        .and_then(Value::as_array);
    let Some(list) = list else {
        return Vec::new();
    };
    list.iter()
        .map(|device| CloudDevice {
            id: device
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            name: device
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            online: device.get("online").and_then(Value::as_bool).unwrap_or(false),
        })
        .filter(|device| !device.id.is_empty())
        .collect()
}

/// The remote-host upsert body for a cloud device (the public entry
/// address follows the subdomain signaling convention).
pub fn device_host_body(device: &CloudDevice) -> Value {
    json!({
        "id": device.id,
        "kind": "remote",
        "label": device.name,
        "addr": format!("{}.9527127.xyz", device.id),
        "status": if device.online { "connected" } else { "disconnected" },
        "detail": "ridge-cloud device",
        "sessions": [],
    })
}

// ── Service ───────────────────────────────────────────────────────────

/// One cloud call in flight.
pub struct CloudService {
    endpoint: KernelEndpoint,
    rx: Option<Receiver<Result<Value, String>>>,
}

impl CloudService {
    pub fn new(endpoint: KernelEndpoint) -> Self {
        Self {
            endpoint,
            rx: None,
        }
    }

    /// Fire one cloud request off-thread (the `cloud_http` proxy).
    pub fn call(&mut self, args: Value) {
        let endpoint = self.endpoint.clone();
        let body = crate::search_service::command_request(
            "cloud_http",
            args,
            &[],
            &uuid::Uuid::new_v4().to_string(),
        );
        let (tx, rx) = channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let result = match client_request(&endpoint, &body) {
                Ok(reply) => {
                    let status = reply.get("status").and_then(Value::as_u64).unwrap_or(0);
                    let inner = reply
                        .get("body")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string();
                    if (200..300).contains(&status) {
                        Ok(Value::String(inner))
                    } else {
                        Err(format!("cloud {status}: {inner}"))
                    }
                }
                Err(error) => Err(error),
            };
            let _ = tx.send(result);
        });
    }

    pub fn poll(&mut self) -> Option<Result<Value, String>> {
        let mut latest = None;
        if let Some(rx) = &self.rx {
            while let Ok(result) = rx.try_recv() {
                latest = Some(result);
            }
        }
        latest
    }
}

fn client_request(endpoint: &KernelEndpoint, body: &Value) -> Result<Value, String> {
    let reply = client_request_json(endpoint, body)?;
    if reply.get("ok").and_then(Value::as_bool) == Some(true) {
        Ok(reply.get("value").cloned().unwrap_or(Value::Null))
    } else {
        Err(reply
            .pointer("/error/message")
            .and_then(Value::as_str)
            .unwrap_or("cloud call failed")
            .to_string())
    }
}

fn client_request_json(endpoint: &KernelEndpoint, body: &Value) -> Result<Value, String> {
    ridge_kernel::client::request_json(endpoint, "POST", "/v1/domain/commands", Some(body))
        .map_err(|error| error.to_string())
}

// ── Token persistence (outside the repo) ──────────────────────────────

pub fn token_path() -> std::path::PathBuf {
    crate::app::settings_dir().join("cloud-auth.json")
}

pub fn save_token(token: &str) {
    let _ = std::fs::write(token_path(), json!({ "token": token }).to_string());
}

pub fn load_token() -> Option<String> {
    let raw = std::fs::read_to_string(token_path()).ok()?;
    let value: Value = serde_json::from_str(&raw).ok()?;
    let token = value.get("token").and_then(Value::as_str)?.to_string();
    (!token.is_empty()).then_some(token)
}

pub fn clear_token() {
    let _ = std::fs::remove_file(token_path());
}

// ── Draw ──────────────────────────────────────────────────────────────

/// What the cloud block asks the app to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CloudAction {
    Login { email: String, password: String },
    Logout,
    Checkin,
    RefreshDevices,
    AddDevice { id: String, name: String },
}

/// Draw the ridge-cloud block (account card / login form / device list).
pub fn draw(ui: &mut egui::Ui, state: &mut CloudState) -> Vec<CloudAction> {
    let mut actions = Vec::new();
    ui.separator();
    ui.label(t("cloud.title"));
    match &state.token {
        Some(token) => {
            let token = token.clone();
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(state.account.clone().unwrap_or_else(|| t("cloud.account").to_string()))
                        .size(crate::ui_kit::TEXT_SM)
                        .strong(),
                );
                if ui.small_button(t("cloud.checkin")).clicked() {
                    actions.push(CloudAction::Checkin);
                }
                if ui.small_button(t("cloud.logout")).clicked() {
                    actions.push(CloudAction::Logout);
                }
            });
            ui.horizontal(|ui| {
                if ui.small_button(t("cloud.refresh_devices")).clicked() {
                    actions.push(CloudAction::RefreshDevices);
                }
            });
            for device in &state.devices {
                let (rect, response) = crate::ui_kit::hover_row(ui);
                let mut add = false;
                ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                    ui.horizontal(|ui| {
                        let (dot_rect, _) =
                            ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                        crate::ui_kit::paint_dot(
                            ui.painter(),
                            dot_rect.center(),
                            3.0,
                            if device.online {
                                egui::Color32::from_rgb(0x36, 0xc2, 0x6e)
                            } else {
                                egui::Color32::GRAY
                            },
                        );
                        ui.label(
                            egui::RichText::new(&device.name).size(crate::ui_kit::TEXT_SM),
                        );
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if ui.small_button(t("cloud.add_host")).clicked() {
                                    add = true;
                                }
                            },
                        );
                    });
                });
                let _ = response;
                if add {
                    actions.push(CloudAction::AddDevice {
                        id: device.id.clone(),
                        name: device.name.clone(),
                    });
                }
            }
            let _ = token;
        }
        None => {
            ui.horizontal(|ui| {
                ui.label(t("cloud.email"));
                ui.add(
                    egui::TextEdit::singleline(&mut state.email)
                        .desired_width(150.0)
                        .hint_text("you@example.com"),
                );
            });
            ui.horizontal(|ui| {
                ui.label(t("cloud.password"));
                ui.add(
                    egui::TextEdit::singleline(&mut state.password)
                        .desired_width(150.0)
                        .password(true),
                );
                let ready = !state.email.trim().is_empty() && !state.password.is_empty();
                if ui
                    .add_enabled(ready, egui::Button::new(t("cloud.login")))
                    .clicked()
                {
                    actions.push(CloudAction::Login {
                        email: state.email.trim().to_string(),
                        password: state.password.clone(),
                    });
                }
            });
        }
    }
    if let Some(status) = &state.status {
        ui.label(egui::RichText::new(status).size(crate::ui_kit::TEXT_XS).weak());
    }
    actions
}
