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


// ── Side-by-side comparator (CHG-190) ─────────────────────────────────

/// One aligned side-by-side row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SideRow {
    pub old: Option<(usize, String)>,
    pub new: Option<(usize, String)>,
    pub changed: bool,
}

/// The `@@ -old,+new @@` start lines out of a hunk header.
fn hunk_starts(header: &str) -> (usize, usize) {
    let parse = |marker: char| -> usize {
        let rest = header.split(marker).nth(1).unwrap_or("");
        rest.split([',', ' '])
            .next()
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    };
    (parse('-'), parse('+'))
}

/// Align the unified hunks into side-by-side rows: context spans both
/// sides; a delete run pairs with the adjacent add run (extras stay
/// one-sided and flag as pure drops/adds).
pub fn side_by_side_rows(diff: &FileDiff) -> Vec<SideRow> {
    let mut rows = Vec::new();
    for hunk in &diff.hunks {
        let (mut old_no, mut new_no) = hunk_starts(&hunk.header);
        old_no = old_no.saturating_sub(1);
        new_no = new_no.saturating_sub(1);
        let mut index = 0usize;
        while index < hunk.lines.len() {
            match hunk.lines[index].kind {
                LineKind::Context => {
                    old_no += 1;
                    new_no += 1;
                    rows.push(SideRow {
                        old: Some((old_no, hunk.lines[index].text.clone())),
                        new: Some((new_no, hunk.lines[index].text.clone())),
                        changed: false,
                    });
                    index += 1;
                }
                _ => {
                    let mut del: Vec<(usize, String)> = Vec::new();
                    let mut ins: Vec<(usize, String)> = Vec::new();
                    while index < hunk.lines.len()
                        && hunk.lines[index].kind != LineKind::Context
                    {
                        match hunk.lines[index].kind {
                            LineKind::Del => {
                                old_no += 1;
                                del.push((old_no, hunk.lines[index].text.clone()));
                            }
                            LineKind::Add => {
                                new_no += 1;
                                ins.push((new_no, hunk.lines[index].text.clone()));
                            }
                            LineKind::Context => unreachable!(),
                        }
                        index += 1;
                    }
                    let total = del.len().max(ins.len());
                    for i in 0..total {
                        rows.push(SideRow {
                            old: del.get(i).cloned(),
                            new: ins.get(i).cloned(),
                            changed: del.get(i).is_some() && ins.get(i).is_some(),
                        });
                    }
                }
            }
        }
    }
    rows
}

/// One side's monospace line with intraline spans tinted (CHG-190).
fn line_job(
    text: &str,
    spans: &[crate::diff_engine::Span],
    color: eframe::egui::Color32,
    font: &eframe::egui::FontId,
) -> eframe::egui::text::LayoutJob {
    use eframe::egui::text::{LayoutJob, TextFormat};
    let mut job = LayoutJob::default();
    let mut cursor = 0usize;
    let mut push = |job: &mut LayoutJob, start: usize, end: usize, bg: eframe::egui::Color32| {
        if start < end {
            let format = TextFormat {
                font_id: font.clone(),
                color,
                background: bg,
                ..Default::default()
            };
            job.append(&text[start..end], 0.0, format);
        }
    };
    for span in spans {
        push(&mut job, cursor, span.start, eframe::egui::Color32::TRANSPARENT);
        push(
            &mut job,
            span.start,
            span.end,
            eframe::egui::Color32::from_rgba_unmultiplied(151, 117, 32, 96),
        );
        cursor = span.end;
    }
    push(
        &mut job,
        cursor,
        text.len(),
        eframe::egui::Color32::TRANSPARENT,
    );
    job
}

/// Render a file diff as the tauri-era side-by-side comparator: dual
/// line-number gutters, aligned rows and intraline word highlights.
pub fn render(ui: &mut eframe::egui::Ui, diff: &FileDiff) {
    use eframe::egui;
    ui.heading(crate::i18n::t_fmt("diff.title_fmt", &[("path", &diff.path)]));
    if diff.hunks.is_empty() {
        ui.label(crate::i18n::t("diff.no_changes"));
        return;
    }
    let font = egui::FontId::monospace(11.0);
    egui::ScrollArea::both().show(ui, |ui| {
        for row in side_by_side_rows(diff) {
            let (old_spans, new_spans) = match (&row.old, &row.new) {
                (Some((_, old_text)), Some((_, new_text))) if row.changed => {
                    crate::diff_engine::word_diff(old_text, new_text)
                }
                _ => (Vec::new(), Vec::new()),
            };
            let old_bg = match &row.old {
                Some(_) if row.changed => egui::Color32::from_rgba_unmultiplied(198, 40, 40, 40),
                Some(_) => egui::Color32::TRANSPARENT,
                None => egui::Color32::from_rgba_unmultiplied(198, 40, 40, 60),
            };
            let new_bg = match &row.new {
                Some(_) if row.changed => egui::Color32::from_rgba_unmultiplied(46, 125, 74, 40),
                Some(_) => egui::Color32::TRANSPARENT,
                None => egui::Color32::from_rgba_unmultiplied(46, 125, 74, 60),
            };
            ui.horizontal(|ui| {
                let (num, text) = match &row.old {
                    Some((number, text)) => (number.to_string(), text.clone()),
                    None => (String::new(), String::new()),
                };
                ui.label(egui::RichText::new(num).monospace().size(10.0).weak());
                let job = line_job(&text, &old_spans, egui::Color32::LIGHT_RED, &font);
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(300.0, 16.0), egui::Sense::hover());
                if old_bg != egui::Color32::TRANSPARENT {
                    ui.painter().rect_filled(rect, 0.0, old_bg);
                }
                let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
                ui.painter()
                    .galley(egui::pos2(rect.min.x + 4.0, rect.min.y + 1.0), galley, egui::Color32::WHITE);
                ui.separator();
                let (num, text) = match &row.new {
                    Some((number, text)) => (number.to_string(), text.clone()),
                    None => (String::new(), String::new()),
                };
                ui.label(egui::RichText::new(num).monospace().size(10.0).weak());
                let job = line_job(&text, &new_spans, egui::Color32::LIGHT_GREEN, &font);
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(300.0, 16.0), egui::Sense::hover());
                if new_bg != egui::Color32::TRANSPARENT {
                    ui.painter().rect_filled(rect, 0.0, new_bg);
                }
                let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
                ui.painter()
                    .galley(egui::pos2(rect.min.x + 4.0, rect.min.y + 1.0), galley, egui::Color32::WHITE);
            });
        }
    });
}
