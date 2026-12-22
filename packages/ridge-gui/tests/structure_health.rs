//! P0 structure health baseline (docs/architecture/95-ui-foundation.md §6).
//!
//! `app.rs` is the known god file: soft thresholds print a WARNING without
//! failing (growth stays non-blocking while P1–P6 land), hard ceilings assert
//! so an accidental explosion still blocks the gate. Actual counts are always
//! logged as the running baseline record.

use std::fs;
use std::path::PathBuf;

const APP_RS_SOFT_LINES: usize = 3500;
const APP_RS_HARD_LINES: usize = 4500;
const RIDGE_APP_SOFT_FIELDS: usize = 110;
const RIDGE_APP_HARD_FIELDS: usize = 150;

fn app_rs_source() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src").join("app.rs");
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
}

fn ridge_app_field_count(source: &str) -> usize {
    let struct_start = source
        .find("pub struct RidgeApp")
        .expect("app.rs must declare pub struct RidgeApp");
    let body_start = source[struct_start..]
        .find('{')
        .map(|offset| struct_start + offset)
        .expect("RidgeApp opening brace");
    let body_end = source[body_start..]
        .find('}')
        .map(|offset| body_start + offset)
        .expect("RidgeApp closing brace");
    source[body_start + 1..body_end]
        .lines()
        .map(str::trim)
        .filter(|line| {
            !line.is_empty()
                && !line.starts_with("//")
                && !line.starts_with('#')
                && line
                    .split_once(':')
                    .map(|(name, _)| {
                        let mut chars = name.chars();
                        matches!(chars.next(), Some(first) if first.is_ascii_alphabetic() || first == '_')
                            && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
                    })
                    .unwrap_or(false)
        })
        .count()
}

#[test]
fn app_rs_line_count_within_baseline() {
    let source = app_rs_source();
    let lines = source.lines().count();
    eprintln!(
        "structure_health: app.rs lines = {lines} (soft {APP_RS_SOFT_LINES}, hard {APP_RS_HARD_LINES})"
    );
    assert!(
        lines <= APP_RS_HARD_LINES,
        "app.rs exploded to {lines} lines (hard cap {APP_RS_HARD_LINES}); split per 95-ui-foundation P6"
    );
    if lines > APP_RS_SOFT_LINES {
        eprintln!(
            "WARNING: app.rs exceeds the soft line budget ({APP_RS_SOFT_LINES}); \
             accelerate the 95-ui-foundation P6 god-struct split"
        );
    }
}

#[test]
fn ridge_app_field_count_within_baseline() {
    let source = app_rs_source();
    let fields = ridge_app_field_count(&source);
    eprintln!(
        "structure_health: RidgeApp fields = {fields} (soft {RIDGE_APP_SOFT_FIELDS}, hard {RIDGE_APP_HARD_FIELDS})"
    );
    assert!(
        fields <= RIDGE_APP_HARD_FIELDS,
        "RidgeApp grew to {fields} fields (hard cap {RIDGE_APP_HARD_FIELDS}); \
         group state into slices per 95-ui-foundation P6"
    );
    if fields > RIDGE_APP_SOFT_FIELDS {
        eprintln!(
            "WARNING: RidgeApp exceeds the soft field budget ({RIDGE_APP_SOFT_FIELDS}); \
             split state slices per 95-ui-foundation P6"
        );
    }
}
