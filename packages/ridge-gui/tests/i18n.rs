//! i18n evidence (CHG-176, acceptance `i18n`): the zh/en catalogs carry
//! identical key sets, no empty messages and matching `{var}` placeholder
//! sets per key; `t` falls back to the key (never panics, never blank),
//! `t_fmt` substitutes placeholders, and the locale switch round-trips
//! through the persisted `lang` shape. Pure model — deterministic
//! (`-- --test-threads=1`).

use std::collections::BTreeSet;

use ridge_gui::i18n::{locale, set_locale, set_locale_from_str, t, t_fmt, Locale};
use ridge_gui::i18n_catalog::{EN, ZH};

fn placeholders(value: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut rest = value;
    while let Some(start) = rest.find('{') {
        let Some(end) = rest[start..].find('}') else {
            break;
        };
        out.insert(rest[start + 1..start + end].to_string());
        rest = &rest[start + end + 1..];
    }
    out
}

#[test]
fn catalogs_share_key_sets_and_placeholders() {
    let zh_keys: BTreeSet<&str> = ZH.iter().map(|(key, _)| *key).collect();
    let en_keys: BTreeSet<&str> = EN.iter().map(|(key, _)| *key).collect();
    assert_eq!(zh_keys.len(), ZH.len(), "zh has no duplicate keys");
    assert_eq!(en_keys.len(), EN.len(), "en has no duplicate keys");
    assert_eq!(zh_keys, en_keys, "zh and en carry identical key sets");
    for (key, value) in ZH.iter().chain(EN.iter()) {
        assert!(!value.is_empty(), "{key} must not be an empty message");
    }
    // Per-key `{var}` placeholder parity across locales.
    for (key, zh_value) in ZH {
        let en_value = EN.iter().find(|(k, _)| k == key).map(|(_, v)| *v).unwrap();
        assert_eq!(
            placeholders(zh_value),
            placeholders(en_value),
            "placeholders must match across locales for {key}"
        );
    }
}

#[test]
fn t_falls_back_to_the_key_never_blank() {
    set_locale(Locale::Zh);
    assert_eq!(t("no.such.key"), "no.such.key");
    set_locale(Locale::En);
    assert_eq!(t("no.such.key"), "no.such.key");
}

#[test]
fn translation_and_interpolation_work() {
    set_locale(Locale::Zh);
    assert_eq!(t("menu.close"), "关闭");
    set_locale(Locale::En);
    assert_eq!(t("menu.close"), "close");
    assert_eq!(
        t_fmt("search.matches_fmt", &[("count", "3")]),
        "3 matches"
    );
    set_locale(Locale::Zh);
    assert_eq!(
        t_fmt("search.matches_fmt", &[("count", "3")]),
        "3 处匹配"
    );
    // Unsubstituted names stay visible (a typo can't silently vanish).
    assert!(t_fmt("search.matches_fmt", &[]).contains("{count}"));
}

#[test]
fn locale_round_trips_through_the_persisted_shape() {
    set_locale_from_str("en");
    assert_eq!(locale(), Locale::En);
    assert_eq!(locale().as_str(), "en");
    set_locale_from_str("zh");
    assert_eq!(locale(), Locale::Zh);
    set_locale_from_str("garbage");
    assert_eq!(locale(), Locale::Zh, "unknown values default to zh");
    assert_eq!(Locale::parse("en").as_str(), "en");
}
