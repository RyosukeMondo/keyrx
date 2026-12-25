//! What is typed stays in memory, and nobody else can ask.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

mod pretend;

use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use pretend::service::{rules, Service, KEYRX};
use pretend::{pause, wait_until, Pretend};

/// Typed as a password: letters no other text of the test has in a row.
const SECRET: [&str; 6] = ["Q", "Z", "J", "X", "K", "V"];

/// Every file below `folder`, as one text.
fn all_files(folder: &Path) -> String {
    let mut all = String::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            all += &all_files(&path);
        } else if path.is_file() {
            all += &format!("\n--- {}\n", path.display());
            all += &String::from_utf8_lossy(&std::fs::read(&path).unwrap());
        }
    }
    all
}

/// A name, a letter or a code of a key of the secret.
fn tells(text: &str) -> bool {
    let words = text.split(|c: char| !c.is_ascii_alphanumeric());
    words.into_iter().any(|word| SECRET.contains(&word))
}

/// Bytes the process has written to anything, by the count of the kernel, and
/// the regular files it has open for writing.
fn written(pid: i32) -> (u64, Vec<String>) {
    let io = std::fs::read_to_string(format!("/proc/{pid}/io")).unwrap();
    let line = io.lines().find_map(|l| l.strip_prefix("wchar: "));
    let mut files = Vec::new();
    for entry in std::fs::read_dir(format!("/proc/{pid}/fd")).unwrap() {
        let entry = entry.unwrap();
        let number = entry.file_name().into_string().unwrap();
        // A connection of another thread can be closed meanwhile.
        let target = std::fs::read_link(entry.path());
        let info = std::fs::read_to_string(format!("/proc/{pid}/fdinfo/{number}"));
        let (Ok(target), Ok(info)) = (target, info) else {
            continue;
        };
        // It reads files of /sys whenever a keyboard comes or goes anywhere.
        let flags = info.lines().find_map(|l| l.strip_prefix("flags:")).unwrap();
        let writes = u32::from_str_radix(flags.trim(), 8).unwrap() & 0b11 != 0;
        let name = target.display().to_string();
        if target.is_file() && writes && !name.ends_with("/said") {
            files.push(name);
        }
    }
    (line.unwrap().parse().unwrap(), files)
}

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn what_is_typed_is_in_no_file_and_no_answer_until_somebody_saves_it() {
    let mut k = Pretend::new("secret");
    let mut service = Service::start(
        &k,
        &rules("A = \"B\"\nSpace = { tap = \"Space\", hold = \"LCtrl\", after = 200 }"),
    );
    let mut out = service.output();
    let status = service.ok(&["status"]);
    assert_eq!(status["recording"], false, "off after a start");

    let mut recording = service.record(&mut k);
    k.tap("Space");
    SECRET.iter().for_each(|n| k.tap(n));
    pause(100);
    assert!(tells(&out.typed().replace(['+', '-'], " ")), "it was typed");
    let mut answers = String::new();
    for words in [
        &["status"][..],
        &["devices"],
        &["profiles", "list"],
        &["profiles", "check", "first"],
    ] {
        answers += &String::from_utf8(service.ask(words).stdout).unwrap();
    }
    for line in ["", "why --ja"] {
        answers += &recording.ok(line).to_string();
    }
    assert!(answers.contains("Space"), "why names keys that decide");
    assert!(!tells(&answers), "{answers}");
    assert!(!tells(&all_files(service.folder.path())));

    // Space can type and stays readable: nothing is written without a yes.
    let file = service.folder.path().join("saved");
    let name = file.to_str().unwrap();
    let asked = recording.ok(&format!("save {name}"));
    assert_eq!(asked["is"], "confirm");
    assert!(!file.exists() && asked.to_string().contains("Space"));
    recording.ok(&format!("save {name} --yes"));
    let saved = std::fs::read_to_string(&file).unwrap();
    assert!(saved.contains("Space") && !tells(&saved), "{saved}");
    let mode = std::fs::metadata(&file).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    let again = recording.ask(&format!("save {name} --yes"));
    assert_eq!(again["error"]["kind"], "files", "never over an old file");
    std::fs::remove_file(&file).unwrap();
    recording.ok(&format!("save {name} --yes --all-keys"));
    assert!(tells(&std::fs::read_to_string(&file).unwrap()));
    std::fs::remove_file(&file).unwrap();

    // It is forgotten when the program that records is killed.
    recording.kill();
    wait_until("the end", || service.ok(&["status"])["recording"] == false);

    service.stop();
    assert!(!tells(&all_files(service.folder.path())), "nor at the end");
    service.again(&k, &[]);
    assert_eq!(service.ok(&["status"])["recording"], false);
}

/// The kernel counts what a process writes: while somebody types, that is the
/// keys themselves and the signs of life, whether it records or not.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn recording_writes_nothing() {
    let mut k = Pretend::new("strace");
    let service = Service::start(&k, &rules("A = \"B\""));
    let worker = service.worker().as_raw();
    let typing = |k: &mut Pretend| {
        let (before, files) = written(worker);
        assert_eq!(files, Vec::<String>::new());
        for _ in 0..200 {
            k.tap("Q");
            pause(1);
        }
        pause(50);
        written(worker).0 - before
    };
    typing(&mut k);
    let off = typing(&mut k);
    let _recording = service.record(&mut k);
    let on = typing(&mut k);
    // 400 events, each with its report: 24 bytes each. A sign of life is two.
    println!("bytes written while typing: {off} without, {on} with recording");
    assert!(on.abs_diff(400 * 48) < 20 && off.abs_diff(400 * 48) < 20);
}

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn there_is_no_network_and_the_socket_is_private() {
    let mut k = Pretend::new("socket");
    let service = Service::start(&k, &rules("A = \"B\""));
    let _recording = service.record(&mut k);
    let socket = service.folder.path().join("run/control.sock");
    let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&socket), 0o600);
    assert_eq!(mode(socket.parent().unwrap()), 0o700);
    let watchdog = service.watchdog_pid();
    for pid in [service.worker(), watchdog] {
        let mut inodes = Vec::new();
        for table in [
            "tcp", "tcp6", "udp", "udp6", "raw", "raw6", "packet", "netlink",
        ] {
            let text = std::fs::read_to_string(format!("/proc/{pid}/net/{table}"));
            for line in text.unwrap_or_default().lines().skip(1) {
                inodes.extend(line.split_whitespace().map(str::to_owned));
            }
        }
        let mut sockets = 0;
        for entry in std::fs::read_dir(format!("/proc/{pid}/fd")).unwrap() {
            let target = std::fs::read_link(entry.unwrap().path());
            let target = target.unwrap_or_default().display().to_string();
            if let Some(inode) = target.strip_prefix("socket:[") {
                sockets += 1;
                let inode = inode.trim_end_matches(']').to_owned();
                assert!(!inodes.contains(&inode), "{target} is a network socket");
            }
        }
        assert!(sockets > 0, "the test looks at the right thing");
    }
}

/// Even if somebody opens up the file: the service asks the kernel who it is.
#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn another_user_gets_no_answer() {
    let k = Pretend::new("user");
    let service = Service::start(&k, &rules("A = \"B\""));
    let folder = service.folder.path();
    let open = |path: &Path| {
        let all = std::fs::Permissions::from_mode(0o777);
        std::fs::set_permissions(path, all).unwrap();
    };
    open(folder);
    open(&folder.join("run"));
    open(&folder.join("run/control.sock"));
    let as_other = || {
        let mut command = Command::new(KEYRX);
        command
            .args(["status", "--socket"])
            .arg(folder.join("run/control.sock"))
            .stdin(Stdio::null());
        command
    };
    assert!(as_other().output().unwrap().status.success(), "this user");
    let other = as_other().uid(12_345).output().unwrap();
    assert!(!other.status.success());
    assert_eq!(String::from_utf8(other.stdout).unwrap(), "");
}

/// Another user who made the socket first would be told which program is in
/// front, and could say that all is well.
#[test]
#[ignore = "needs another user: scripts/uinput-tests.sh"]
fn a_service_of_another_user_is_not_asked() {
    use std::os::unix::fs::PermissionsExt;
    let folder = tempfile::tempdir().unwrap();
    let all = std::fs::Permissions::from_mode(0o777);
    std::fs::set_permissions(folder.path(), all).unwrap();
    let (socket, heard) = (folder.path().join("s"), folder.path().join("heard"));
    let server = "import socket, sys\ns = socket.socket(socket.AF_UNIX)\n\
                  s.bind(sys.argv[1])\ns.listen()\nc, _ = s.accept()\n\
                  open(sys.argv[2], 'wb').write(c.recv(100) or b'nothing')\n";
    for (uid, expected) in [(12_345, false), (0, true)] {
        let mut server = Command::new("python3")
            .args(["-c", server])
            .args([&socket, &heard])
            .uid(uid)
            .spawn()
            .unwrap();
        wait_until("the server", || socket.exists());
        pause(200);
        let mut client = Command::new(KEYRX);
        client.args(["status", "--socket"]).arg(&socket);
        let output = client.stdin(Stdio::null()).output().unwrap();
        assert!(!output.status.success());
        server.wait().unwrap();
        let heard = std::fs::read_to_string(&heard).unwrap();
        assert_eq!(heard != "nothing", expected, "{heard}");
        let said = String::from_utf8_lossy(&output.stderr).into_owned();
        assert_eq!(said.contains("another user"), !expected, "{said}");
        std::fs::remove_file(&socket).unwrap();
    }
}

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn nonsense_on_the_socket_does_no_harm() {
    let mut k = Pretend::new("nonsense");
    let service = Service::start(&k, &rules("A = \"B\""));
    let mut out = service.output();
    let connect = || UnixStream::connect(service.folder.path().join("run/control.sock")).unwrap();
    let mut long = connect();
    // Refused in the middle, so writing can fail.
    let _ = long.write_all(&vec![b'x'; 1 << 20]);
    let mut nonsense = connect();
    let limit = Some(Duration::from_secs(2));
    nonsense.set_read_timeout(limit).unwrap();
    nonsense
        .write_all(b"\x00\xff{]\n{\"v\":9,\"id\":3,\"ask\":\"new\"}\n")
        .unwrap();
    let mut answer = String::new();
    wait_until("two answers", || {
        let mut bytes = [0; 4096];
        let n = nonsense.read(&mut bytes).unwrap();
        answer += std::str::from_utf8(&bytes[..n]).unwrap();
        answer.lines().count() == 2
    });
    assert!(answer.contains("not_understood") && answer.contains("other_version"));
    k.tap("A");
    out.expect("+B -B");
}
