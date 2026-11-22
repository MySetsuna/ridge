//! Multi-host evidence (CHG-179, acceptance `multi_host`): the registry
//! request contracts (upsert body, remove route, status badge keys) plus
//! a real kernel round-trip — register a host, see it listed with its
//! status badge, surface an honest attach outcome for an unknown session,
//! remove it and see the registry empty again. Deterministic:
//! `-- --test-threads=1`.

use std::time::{Duration, Instant};

use ridge_client::probe::boot_inprocess;
use ridge_core::remote::{HostKind, HostStatus};
use ridge_gui::hosts_panel::{
    kind_label, remove_path, status_key, upsert_body, HostsAction, HostsService,
};

fn wait_hosts(service: &mut HostsService) -> Result<Vec<ridge_core::remote::HostRecord>, String> {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        if let Some(result) = service.poll() {
            return result;
        }
        assert!(Instant::now() < deadline, "hosts snapshot deadline");
        std::thread::sleep(Duration::from_millis(25));
    }
}

fn wait_action(service: &mut HostsService) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        if let Some(result) = service.poll_action() {
            return result;
        }
        assert!(Instant::now() < deadline, "hosts action deadline");
        std::thread::sleep(Duration::from_millis(25));
    }
}

#[test]
fn registry_requests_match_the_kernel_contract() {
    let body = upsert_body("h1", "office", "192.168.1.10:7717", false);
    assert_eq!(body["id"], "h1");
    assert_eq!(body["kind"], "remote");
    assert_eq!(body["label"], "office");
    assert_eq!(body["addr"], "192.168.1.10:7717");
    assert_eq!(body["status"], "disconnected", "fresh registrations start disconnected");
    assert_eq!(body["sessions"], serde_json::json!([]));
    let rdg = upsert_body("h2", "lab", "10.0.0.2:7717", true);
    assert_eq!(rdg["kind"], "rdg");
    assert_eq!(remove_path("h1"), "/v1/domain/remote-hosts/h1");
    // Status badge keys resolve in both locales.
    for (status, key) in [
        (HostStatus::Connecting, status_key(HostStatus::Connecting)),
        (HostStatus::Connected, status_key(HostStatus::Connected)),
        (HostStatus::Disconnected, status_key(HostStatus::Disconnected)),
        (HostStatus::Error, status_key(HostStatus::Error)),
    ] {
        for locale in [ridge_gui::i18n::Locale::Zh, ridge_gui::i18n::Locale::En] {
            ridge_gui::i18n::set_locale(locale);
            assert_ne!(ridge_gui::i18n::t(key), key, "{status:?} badge under {locale:?}");
        }
    }
    assert_eq!(kind_label(HostKind::Remote), "remote");
    assert_eq!(kind_label(HostKind::Rdg), "rdg");
}

#[test]
fn registry_round_trips_through_the_kernel() {
    let root = std::env::temp_dir().join(format!("ridge-hosts-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).expect("fixture dir");
    let kernel = boot_inprocess(root.clone()).expect("kernel boot");
    let mut service = HostsService::new(kernel.endpoint.clone());

    // Register a host through the upsert route.
    assert!(service.act(&HostsAction::Upsert {
        id: "h1".into(),
        label: "office".into(),
        addr: "192.168.1.10:7717".into(),
        rdg: false,
    }));
    wait_action(&mut service).expect("upsert succeeds");
    service.refresh();
    let hosts = wait_hosts(&mut service).expect("hosts read");
    let host = hosts.iter().find(|host| host.id == "h1").expect("h1 listed");
    assert_eq!(host.label, "office");
    assert_eq!(host.kind, HostKind::Remote);
    assert_eq!(host.status, HostStatus::Disconnected);
    assert!(host.sessions.is_empty(), "fresh host has no sessions");

    // Attaching an unknown session must give a definite, honest outcome —
    // a clean error, never a silent success.
    assert!(service.act(&HostsAction::Attach {
        host_id: "h1".into(),
        session_id: "no-such-session".into(),
    }));
    let attach = wait_action(&mut service);
    assert!(
        attach.is_err(),
        "attaching an unknown session must be rejected: {attach:?}"
    );

    // Remove the host; the registry empties again.
    assert!(service.act(&HostsAction::Remove("h1".into())));
    wait_action(&mut service).expect("remove succeeds");
    service.refresh();
    let hosts = wait_hosts(&mut service).expect("hosts read");
    assert!(
        !hosts.iter().any(|host| host.id == "h1"),
        "removed host must leave the registry: {hosts:?}"
    );
}

// ── Dock region picker (CHG-196) ──────────────────────────────────────

#[test]
fn dock_regions_map_to_split_geometry() {
    use ridge_gui::hosts_panel::{dock_regions, region_axis, region_zone, DockRegion};
    use ridge_gui::workspace::{Axis, DropZone};
    let regions: Vec<DockRegion> = dock_regions().iter().map(|(r, _)| *r).collect();
    assert_eq!(
        regions,
        vec![
            DockRegion::Left,
            DockRegion::Right,
            DockRegion::Top,
            DockRegion::Bottom,
        ]
    );
    // Every label resolves in both locales.
    for (_, key) in dock_regions() {
        for locale in [ridge_gui::i18n::Locale::Zh, ridge_gui::i18n::Locale::En] {
            ridge_gui::i18n::set_locale(locale);
            assert_ne!(ridge_gui::i18n::t(key), key, "{key} under {locale:?}");
        }
    }
    assert_eq!(region_zone(DockRegion::Left), DropZone::Left);
    assert_eq!(region_zone(DockRegion::Bottom), DropZone::Bottom);
    assert_eq!(region_axis(DockRegion::Left), Axis::Horizontal);
    assert_eq!(region_axis(DockRegion::Right), Axis::Horizontal);
    assert_eq!(region_axis(DockRegion::Top), Axis::Vertical);
    assert_eq!(region_axis(DockRegion::Bottom), Axis::Vertical);
}
