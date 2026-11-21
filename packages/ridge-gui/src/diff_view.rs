//! Diff view slice 1 (CHG-152): per-file unified diffs from the kernel git
//! read surface, parsed into a hunk/line model (byte-exact text preserved),
//! rendered line-by-line. Fetching runs on a one-shot background thread.

#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc::{channel, Receiver};

#[cfg(not(target_arch = "wasm32"))]
use ridge_kernel::client;
#[cfg(not(target_arch = "wasm32"))]
use ridge_kernel::registry::KernelEndpoint;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LineKind {
    Add,
    Del,
    Context,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: LineKind,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hunk {
    pub header: String,
    pub lines: Vec<DiffLine>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileDiff {
    pub path: String,
    pub hunks: Vec<Hunk>,
}

/// Parse one unified-diff document into hunks (multiple files supported).
pub fn parse_unified_diff(text: &str) -> Vec<FileDiff> {
    let mut files: Vec<FileDiff> = Vec::new();
    let mut current: Option<FileDiff> = None;
    let mut hunk: Option<Hunk> = None;
    for line in text.lines() {
        if let Some(path) = line.strip_prefix("+++ ").unwrap_or("").split('\t').next() {
            if line.starts_with("+++ ") {
                if let Some(done) = hunk.take() {
                    if let Some(file) = current.as_mut() {
                        file.hunks.push(done);
                    }
                }
                let path = path.strip_prefix("b/").unwrap_or(path).to_string();
                current = Some(FileDiff {
                    path,
                    hunks: Vec::new(),
                });
                continue;
            }
        }
        if line.starts_with("--- ") {
            continue;
        }
        if line.starts_with("@@") {
            if let Some(done) = hunk.take() {
                if let Some(file) = current.as_mut() {
                    file.hunks.push(done);
                }
            }
            hunk = Some(Hunk {
                header: line.to_string(),
                lines: Vec::new(),
            });
            continue;
        }
        let Some(active) = hunk.as_mut() else {
            continue;
        };
        let (kind, text) = if let Some(rest) = line.strip_prefix('+') {
            (LineKind::Add, rest)
        } else if let Some(rest) = line.strip_prefix('-') {
            (LineKind::Del, rest)
        } else if let Some(rest) = line.strip_prefix(' ') {
            (LineKind::Context, rest)
        } else if line == "\\ No newline at end of file" {
            continue;
        } else {
            (LineKind::Context, line)
        };
        active.lines.push(DiffLine {
            kind,
            text: text.to_string(),
        });
    }
    if let Some(done) = hunk.take() {
        if let Some(file) = current.as_mut() {
            file.hunks.push(done);
        }
    }
    if let Some(file) = current {
        files.push(file);
    }
    files
}

/// Background per-file diff fetch (`cached` selects staged vs working tree).
#[cfg(not(target_arch = "wasm32"))]
pub struct DiffService {
    endpoint: KernelEndpoint,
    rx: Option<Receiver<Result<FileDiff, String>>>,
}

#[cfg(not(target_arch = "wasm32"))]
impl DiffService {
    pub fn new(endpoint: KernelEndpoint) -> Self {
        Self {
            endpoint,
            rx: None,
        }
    }

    pub fn fetch(&mut self, repo_root: String, path: String, cached: bool) {
        let endpoint = self.endpoint.clone();
        let (tx, rx) = channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let result = client::read_domain_git_diff_file(
                &endpoint,
                &repo_root,
                &path,
                Some(cached),
            )
            .map_err(|error| error.to_string())
            .and_then(|text| {
                let text = text.unwrap_or_default();
                let mut files = parse_unified_diff(&text);
                if files.is_empty() {
                    Ok(FileDiff {
                        path: path.clone(),
                        hunks: Vec::new(),
                    })
                } else {
                    let mut file = files.remove(0);
                    file.path = path.clone();
                    Ok(file)
                }
            });
            let _ = tx.send(result);
        });
    }

    pub fn poll(&mut self) -> Option<Result<FileDiff, String>> {
        let mut latest = None;
        if let Some(rx) = &self.rx {
            while let Ok(result) = rx.try_recv() {
                latest = Some(result);
            }
        }
        latest
    }
}

/// Render a file diff line-by-line (colored gutters, monospace text).
pub fn render(ui: &mut eframe::egui::Ui, diff: &FileDiff) {
    use eframe::egui;
    ui.heading(crate::i18n::t_fmt("diff.title_fmt", &[("path", &diff.path)]));
    if diff.hunks.is_empty() {
        ui.label(crate::i18n::t("diff.no_changes"));
        return;
    }
    for hunk in &diff.hunks {
        ui.label(egui::RichText::new(&hunk.header).weak().monospace());
        for line in &hunk.lines {
            let (marker, color) = match line.kind {
                LineKind::Add => ("+", egui::Color32::from_rgb(0x2e, 0x7d, 0x32)),
                LineKind::Del => ("-", egui::Color32::from_rgb(0xc6, 0x28, 0x28)),
                LineKind::Context => (" ", egui::Color32::GRAY),
            };
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(color, marker);
                ui.add(egui::Label::new(egui::RichText::new(&line.text).monospace()).wrap());
            });
        }
    }
}
