//! Interface language (CHG-176): the tauri-era LangSwitch seam — a global
//! locale (zh by default, matching the old product), `t(key)` lookup with
//! key fallback (unknown keys render as themselves, never panic) and
//! `t_fmt(key, vars)` for `{name}` interpolation. The zh/en catalogs live
//! in [`crate::i18n_catalog`] and must carry identical key sets (test-
//! pinned). Only user-visible chrome is cataloged; deep diagnostics stay
//! in their original English (the old catalog's "深层内部日志不在此列").

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Locale {
    Zh,
    En,
}

impl Locale {
    pub fn as_str(self) -> &'static str {
        match self {
            Locale::Zh => "zh",
            Locale::En => "en",
        }
    }
    pub fn parse(text: &str) -> Self {
        match text {
            "en" => Locale::En,
            _ => Locale::Zh,
        }
    }
}

/// 0 = zh (default), 1 = en.
static LOCALE: AtomicU8 = AtomicU8::new(0);

pub fn set_locale(locale: Locale) {
    LOCALE.store(
        match locale {
            Locale::Zh => 0,
            Locale::En => 1,
        },
        Ordering::Relaxed,
    );
}

pub fn locale() -> Locale {
    match LOCALE.load(Ordering::Relaxed) {
        1 => Locale::En,
        _ => Locale::Zh,
    }
}

pub fn set_locale_from_str(text: &str) {
    set_locale(Locale::parse(text));
}

type Catalog = BTreeMap<&'static str, &'static str>;

static MAPS: OnceLock<(Catalog, Catalog)> = OnceLock::new();

fn maps() -> &'static (Catalog, Catalog) {
    MAPS.get_or_init(|| {
        let build = |entries: &[(&'static str, &'static str)]| {
            entries
                .iter()
                .map(|(key, value)| (*key, *value))
                .collect::<Catalog>()
        };
        (
            build(crate::i18n_catalog::ZH),
            build(crate::i18n_catalog::EN),
        )
    })
}

/// Translate `key` under the current locale. Unknown keys render as
/// themselves — the UI can never lose a label to a typo.
pub fn t<'a>(key: &'a str) -> &'a str {
    let (zh, en) = maps();
    let map = match locale() {
        Locale::Zh => zh,
        Locale::En => en,
    };
    map.get(key).copied().unwrap_or(key)
}

/// Translate `key` and substitute `{name}` placeholders.
pub fn t_fmt<'a>(key: &'a str, vars: &[(&str, &str)]) -> String {
    let mut out = t(key).to_string();
    for (name, value) in vars {
        out = out.replace(&format!("{{{name}}}"), value);
    }
    out
}
