use super::*;

#[test]
fn editing_requires_a_separate_launcher_and_the_same_origin_and_token() {
    let mut v = viewer();
    for path in ["/draft", "/save"] {
        let req = post(path).replace("Content-Length:", "X-Keyrx-Edit: {}\r\nContent-Length:");
        v.access = Access::ReadOnly;
        assert!(v.answer(req.as_bytes()).is_err());
        v.access = Access::FileEditor;
        assert!(v.answer(req.as_bytes()).is_ok());
        for bad in [
            post(path),
            req.replace("test", "wrong"),
            req.replace("same-origin", "cross-site"),
            req.replace(ORIGIN, "null"),
            req.replace("X-Keyrx-Edit:", "X-Keyrx-Edit: {}\r\nX-Keyrx-Edit:"),
            req.replace("{}", &"a".repeat(4097)),
            req.replace("Length: 0", "Length: 1"),
            req.replace(path, "/state"),
            req.replace(path, "/apply"),
        ] {
            assert!(v.answer(bad.as_bytes()).is_err());
        }
    }
}

#[test]
fn only_an_authenticated_file_editor_can_extend_a_draft_without_calling_the_adapter() {
    let mut v = viewer();
    let ping = post("/ping");
    let before = v.until;
    for access in [Access::ReadOnly, Access::ServiceEditor] {
        v.access = access;
        assert!(v.answer(ping.as_bytes()).is_err());
    }
    v.access = Access::FileEditor;
    for bad in [
        ping.replace("test", "wrong"),
        ping.replace("X-Keyrx:", "X-Keyrx-Edit: restore\r\nX-Keyrx:"),
        ping.replace("same-origin", "cross-site"),
    ] {
        assert!(v.answer(bad.as_bytes()).is_err());
    }
    assert_eq!(v.until, before);
    let reply = v.answer(ping.as_bytes()).unwrap();
    assert_eq!(reply.body.as_ref(), br#"{"ok":true}"#);
    assert!(v.until > before);
}

#[test]
fn only_the_file_editor_can_request_a_second_read_only_snapshot() {
    let mut v = viewer();
    let request = post("/current");
    for access in [Access::ReadOnly, Access::ServiceEditor] {
        v.access = access;
        assert!(v.answer(request.as_bytes()).is_err());
    }
    v.access = Access::FileEditor;
    assert!(v.answer(request.as_bytes()).is_ok());
    for bad in [
        request.replace("test", "wrong"),
        request.replace("X-Keyrx:", "X-Keyrx-Edit: custom\r\nX-Keyrx:"),
        request.replace("same-origin", "cross-site"),
    ] {
        assert!(v.answer(bad.as_bytes()).is_err());
    }
}

#[test]
fn service_operations_cannot_be_requested_from_other_launchers() {
    let mut v = viewer();
    for access in [Access::ReadOnly, Access::FileEditor] {
        v.access = access;
        assert!(v.answer(post("/state").as_bytes()).is_ok());
        for route in [
            "/prepare",
            "/try",
            "/register",
            "/row",
            "/reload",
            "/layout",
            "/layouts",
            "/preview",
            "/end",
            "/renew",
            "/save",
            "/draft",
        ] {
            assert!(v.answer(post(route).as_bytes()).is_err());
        }
    }
}
