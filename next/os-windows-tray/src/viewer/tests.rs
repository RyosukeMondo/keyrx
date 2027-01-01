#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use super::*;

fn view(folder: &std::path::Path, consent: Option<fn(Consent, Cancellation) -> bool>) -> Viewer {
    Viewer::new(
        folder.to_owned(),
        || panic!("must not open the service connection"),
        consent,
    )
}

#[test]
fn only_the_displayed_source_and_generation_can_be_reloaded() {
    let target = |file: &str, loaded_ms| {
        Some(Target {
            recovery: None,
            file: Some(file.into()),
            expected: Some("daily".into()),
            loaded_ms: Some(loaded_ms),
        })
    };
    let mut shown = Shown::default();
    assert!(shown.request(0).is_err());
    let old = shown.update(target("daily.original", 100));
    assert_eq!(old, shown.update(target("daily.original", 100)));
    let new = shown.update(target("daily.original", 101));
    assert!(shown.request(old).is_err());
    let latest = shown.update(target("daily.replacement", 101));
    assert!(shown.request(new).is_err());
    assert!(matches!(
        shown.request(latest),
        Ok(Ask::Reload { file, loaded_ms: Some(101), .. }) if file == "daily.replacement"
    ));
    shown.update(None);
    assert!(shown.request(latest).is_err());
}

#[test]
fn rejected_admin_actions_never_open_a_pipe() {
    let folder = tempfile::tempdir().unwrap();
    let view = view(folder.path(), Some(|_, _| false));
    for path in ["/reload", "/prepare", "/try"] {
        assert!(view.call(path, 1, 1).get("error").is_some());
    }
}

#[test]
fn a_cancellation_can_arrive_before_or_after_preparation() {
    let folder = tempfile::tempdir().unwrap();
    let view = view(folder.path(), None);
    view.call("/end", 2, 1).get("ok").unwrap();
    assert!(view.call("/prepare", 2, 1).get("error").is_some());
    assert!(view.call("/try", 2, 1).get("error").is_some());
    view.call("/prepare", 3, 1).get("ok").unwrap();
    assert!(view.lease.busy());
    view.call("/end", 3, 1).get("ok").unwrap();
    assert!(!view.lease.busy());
    assert!(view.call("/try", 3, 1).get("error").is_some());
    assert!(view.call("/renew", 3, 1).get("error").is_some());
}

#[test]
fn a_trial_prepared_for_an_old_generation_cannot_open_a_pipe() {
    let folder = tempfile::tempdir().unwrap();
    let view = view(folder.path(), None);
    let target = |loaded_ms| {
        Some(Target {
            recovery: None,
            file: None,
            expected: Some("settings".into()),
            loaded_ms: Some(loaded_ms),
        })
    };
    let rev = lock(&view.shown).update(target(100));
    view.call("/prepare", 1, rev).get("ok").unwrap();
    lock(&view.shown).update(target(101));
    assert!(view.call("/try", 1, rev).get("error").is_some());
    assert!(!view.lease.busy());
}

fn raised(allow: bool) -> Viewer {
    let view = Viewer::new(
        PathBuf::new(),
        || panic!("must not connect"),
        Some(move |_: Consent, _: Cancellation| allow),
    );
    lock(&view.shown).update(Some(Target {
        recovery: None,
        file: Some("sample".into()),
        expected: Some("daily".into()),
        loaded_ms: Some(123),
    }));
    view
}

fn answer(view: &Viewer, id: u64) -> Value {
    for _ in 0..200 {
        let reply = view.call("/prepare", id, 1);
        if reply.get("waiting").is_none() {
            return reply;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("missing answer")
}

#[test]
fn only_the_same_attempt_can_collect_a_grant_and_only_once() {
    let view = raised(true);
    assert_eq!(view.call("/prepare", 1, 1).get("waiting").unwrap(), true);
    assert!(view.call("/try", 1, 1).get("error").is_some());
    assert!(view.call("/reload", 1, 1).get("error").is_some());
    assert!(view.call("/prepare", 1, 2).get("error").is_some());
    let grant = answer(&view, 1);
    assert_eq!(grant.get("again").unwrap(), true);
    assert!(grant.get("remaining").unwrap().as_u64().unwrap() <= 20_000);
    assert!(view.call("/prepare", 1, 1).get("error").is_some());
    assert!(view.call("/end", 1, 1).get("ok").is_some());
    assert!(view.call("/try", 1, 1).get("error").is_some());
    assert!(view.call("/prepare", 1, 1).get("error").is_some());
}

#[test]
fn refusal_and_cancellation_leave_no_permission_for_a_retry() {
    let view = raised(false);
    assert_eq!(view.call("/prepare", 1, 1).get("waiting").unwrap(), true);
    assert!(answer(&view, 1)
        .get("error")
        .unwrap()
        .get("message")
        .unwrap()
        .as_str()
        .unwrap()
        .contains("許可"));
    assert!(!view.lease.busy());
    assert_eq!(view.call("/prepare", 2, 1).get("waiting").unwrap(), true);
    assert!(view.call("/end", 2, 0).get("ok").is_some());
    assert!(view.call("/try", 2, 0).get("error").is_some());
    assert!(view.call("/prepare", 2, 1).get("error").is_some());
    assert_eq!(view.call("/prepare", 3, 1).get("waiting").unwrap(), true);
}

#[test]
fn closing_a_view_cancels_an_unanswered_question_without_blocking() {
    use std::sync::mpsc;
    let (send, receive) = mpsc::channel();
    let view = Viewer::new(
        PathBuf::new(),
        || panic!("must not connect"),
        Some(move |_: Consent, stop: Cancellation| loop {
            if stop.expired() {
                let _ = send.send(());
                return false;
            }
            std::thread::sleep(Duration::from_millis(5));
        }),
    );
    lock(&view.shown).update(Some(Target {
        recovery: None,
        file: Some("sample".into()),
        expected: Some("daily".into()),
        loaded_ms: Some(123),
    }));
    assert_eq!(view.call("/reload", 1, 1).get("waiting").unwrap(), true);
    assert_eq!(view.call("/reload", 1, 1).get("waiting").unwrap(), true);
    drop(view);
    receive.recv_timeout(Duration::from_secs(2)).unwrap();
}

#[test]
fn geometry_has_only_positions_and_cannot_clobber_another_window() {
    let folder = tempfile::tempdir().unwrap();
    let one = view(folder.path(), None);
    let two = view(folder.path(), None);
    for page in [&one, &two] {
        assert!(page.call("/layouts", 0, 0)["saved"].is_null());
    }
    let mut layout =
        json!({"id":"","kind":"custom","rows":[[["B",1.25,0,false],["Fn",1,0,false]]]});
    let put = |page: &Viewer, v: &Value| page.handle("/layout", 1, 1, &v.to_string());
    assert_eq!(put(&one, &layout)["ok"], true);
    assert!(put(&two, &layout).get("error").is_some());
    assert_eq!(two.call("/layouts", 0, 0)["saved"], layout);
    layout["history"] = json!("reject");
    assert!(put(&one, &layout).get("error").is_some());
    layout.as_object_mut().unwrap().remove("history");
    layout["rows"][0][1][0] = json!("B");
    assert!(put(&one, &layout).get("error").is_some());
}

#[test]
#[cfg(not(windows))]
fn saving_requires_a_current_selection_and_never_persists_handles() {
    let dir = tempfile::tempdir().unwrap();
    let page = view(dir.path(), None);
    let before = page.call("/layouts", 0, 0);
    let device = &before["devices"][0];
    let data = json!({"id":"sample","kind":"custom","rows":[[["A",1,0,false]]]});
    let put = |v: &Value| page.handle("/layout", 1, 1, &v.to_string());
    assert!(put(&data).get("error").is_some());
    let mut select = data.clone();
    select["selected"] = device.clone();
    select["selected"]["handle"] = json!("replaced");
    assert!(put(&select).get("error").is_some());
    assert!(page
        .handle("/register", 2, 1, &select["selected"].to_string())
        .get("error")
        .is_some());
    select["selected"] = device.clone();
    assert_eq!(put(&select)["ok"], true);
    let after = page.call("/layouts", 0, 0);
    assert_eq!(after["confirmed"], true);
    assert_eq!(after["saved"], data);
    let reopened = view(dir.path(), None).call("/layouts", 0, 0);
    assert_eq!(reopened["confirmed"], false);
    assert_eq!(reopened["saved"], data);
}

#[test]
fn damaged_diagrams_are_not_missing_or_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let page = view(dir.path(), None);
    let path = dir.path().join(".keyrx-layout.json");
    assert_eq!(page.call("/layouts", 0, 0)["corrupt"], false);
    for bad in ["", "{", r#"{"id":"","kind":"custom","rows":[]}"#] {
        std::fs::write(&path, bad).unwrap();
        let inventory = page.call("/layouts", 0, 0);
        assert_eq!(inventory["corrupt"], true);
        assert!(inventory["saved"].is_null());
        let data = json!({"id":"","kind":"custom","rows":[[["B",1,0,false]]]});
        assert!(page
            .handle("/layout", 1, 1, &data.to_string())
            .get("error")
            .is_some());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), bad);
    }
}
