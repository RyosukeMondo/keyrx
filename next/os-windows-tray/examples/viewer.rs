//! End-to-end test on a pretend computer, never touches the user's service.
//! Playwright supplies a throwaway folder with a copy of the public example.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
fn main() {
    use keyrx_host::answers::Answers;
    use keyrx_host::beat::Unwatched;
    use keyrx_host::choice::Choice;
    use keyrx_host::client::Client;
    use keyrx_host::control;
    use keyrx_host::fake::Computer;
    use keyrx_host::load::ProfileFiles;
    use keyrx_host::orders::{Desk, Order};
    use keyrx_host::others::Others;
    use keyrx_host::profiles::{Kept, Profiles};
    use keyrx_host::protocol::Presence;
    use keyrx_host::{Os, Service, Setup};
    use keyrx_os_windows_tray::http;
    use keyrx_os_windows_tray::viewer::{Cancellation, Consent, Viewer, ASSETS};
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    let root = PathBuf::from(std::env::args_os().nth(1).expect("a temporary directory"));
    let parity = std::env::args().nth(2).as_deref() == Some("--parity");
    let folder = if parity {
        root.join(".config/keyrx-next/profiles")
    } else {
        root.join("profiles")
    };
    #[cfg(windows)]
    let socket = {
        assert!(std::path::Path::new(r"C:\keyrx-test-vm").exists());
        PathBuf::from(format!(
            r"\\.\pipe\keyrx-display-test-{}",
            std::process::id()
        ))
    };
    #[cfg(unix)]
    let socket = if parity {
        root.join(".local/state/keyrx-next/control.sock")
    } else {
        root.join(format!("socket-{}", std::process::id()))
    };
    let computer = Computer::live();
    computer.plug(&["JIS"]);
    let (desk, orders) = Desk::new(computer.waker());
    let loader = Arc::new(ProfileFiles::in_this_process());
    let profiles = Profiles::new(folder.clone(), loader.clone(), Duration::from_secs(2));
    let kept = Kept::new(&root, loader);
    // Like the real tray, use the first profile only on first launch.
    let profile = kept.read(&profiles).0.or_else(|| {
        profiles
            .load(if parity { "dvorak_jis_layers" } else { "daily" })
            .ok()
    });
    let setup = Setup {
        choice: Choice::Named(vec!["JIS".into()]),
        profile,
        trial: 15_000_000,
        crashes: 0,
        block: None,
        notes: vec![],
        why_blocked: vec![],
        record_without_session: false,
        others: Others::default(),
    };
    let mut service = Service::new(computer, Unwatched, orders, setup).unwrap();
    assert!(desk.give(Order::Session(Presence::Present)));
    let kept = Mutex::new(kept);
    let answers = Answers {
        desk,
        profiles,
        kept,
    };
    #[cfg(unix)]
    let listener = control::open(&socket).unwrap();
    #[cfg(windows)]
    use keyrx_host::platform::Platform as _;
    #[cfg(windows)]
    use keyrx_os_windows::windows::Pc;
    #[cfg(windows)]
    let listener = Pc.listen(&socket).unwrap();
    control::serve(listener, Arc::new(answers)).unwrap();
    std::thread::spawn(move || service.run().unwrap());
    // A pretend native dialog. A test can leave it open while it checks
    // that HTTP still answers, then refuse, approve, cancel or close.
    let prompt = std::env::args()
        .nth(2)
        .filter(|s| s == "--prompt")
        .map(|_| {
            move |_: Consent, stop: Cancellation| {
                while !stop.expired() {
                    let answer = std::fs::read_to_string(root.join("answer")).unwrap_or_default();
                    match answer.as_str() {
                        "no" => return false,
                        "yes" => return true,
                        _ => std::thread::sleep(Duration::from_millis(25)),
                    }
                }
                false
            }
        });
    #[cfg(unix)]
    let connect = move || Client::connect(&socket);
    #[cfg(windows)]
    let connect = move || Pc.connect(&socket).map(Client::over);
    let page = Viewer::new(folder, connect, prompt);
    // A private pipe to the test runner. Never put the URL into test logs.
    http::serve(
        |url| {
            println!("{url}");
            true
        },
        ASSETS,
        move |path, attempt, revision, data| page.handle(path, attempt, revision, data),
    )
    .unwrap();
}
