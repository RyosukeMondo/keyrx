//! Desktops without a screen, windows on them, and `keyrx apps` that looks.

use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

use nix::sys::signal::{kill, Signal};
use nix::unistd::Pid;
use tempfile::TempDir;

use crate::pretend::service::KEYRX;

/// Must never be seen anywhere.
pub const TITLE: &str = "private-title";

/// Starting a program takes a while on a busy computer, above all if it comes
/// from the disk. A program that starts in the first 0.3 s of Openbox needs 5 s,
/// without keyrx, too. That is no fault of keyrx, so the
/// tests wait for the program first and measure keyrx from then on.
pub const LIMIT: Duration = Duration::from_secs(60);

/// How long keyrx may take to name a window whose program runs.
const NAMED: u64 = 6;

#[track_caller]
pub fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < LIMIT, "waited too long for: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

pub struct Desktop {
    folder: TempDir,
    env: Vec<(String, String)>,
    /// The desktop itself is the first.
    running: Vec<Child>,
}

impl Desktop {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().to_str().unwrap().to_owned();
        let env = ["XDG_RUNTIME_DIR", "HOME"];
        let env = env.map(|name| (name.to_owned(), path.clone())).to_vec();
        Self {
            folder,
            env,
            running: Vec::new(),
        }
    }

    pub fn set(&mut self, name: &str, value: &str) {
        self.env.retain(|(n, _)| n != name);
        self.env.push((name.into(), value.into()));
    }

    /// Only the variables of this desktop.
    pub fn put_into(&self, command: &mut Command) {
        let env = self.env.iter().map(|(n, v)| (n, v));
        command.envs(env);
    }

    fn command(&self, program: &str, words: &[&str]) -> Command {
        let mut command = Command::new(program);
        command.args(words).env_clear();
        command.env("PATH", "/usr/bin:/bin").env("LANG", "C.UTF-8");
        self.put_into(&mut command);
        command
    }

    /// The place of a new program among those that run.
    pub fn start(&mut self, program: &str, words: &[&str]) -> usize {
        let mut command = self.command(program, words);
        if std::env::var("SHOW").unwrap_or_default().is_empty() {
            command.stdout(Stdio::null()).stderr(Stdio::null());
        }
        self.running.push(command.spawn().unwrap());
        self.running.len() - 1
    }

    /// An empty screen with a server that wants a cookie.
    pub fn x11(display: u32) -> Self {
        let mut this = Self::new();
        let name = format!(":{display}");
        let cookies = this.folder.path().join("cookies");
        let cookies = cookies.to_str().unwrap().to_owned();
        this.set("DISPLAY", &name);
        this.set("XAUTHORITY", &cookies);
        std::fs::write(&cookies, "").unwrap();
        let cookie = "0123456789abcdef0123456789abcdef";
        let added = this.command("xauth", &["add", &name, ".", cookie]).status();
        assert!(added.unwrap().success());
        // Of several servers that start at once and make this folder, all but one
        // end with an error.
        std::fs::create_dir_all("/tmp/.X11-unix").unwrap();
        this.start("Xvfb", &[&name, "-auth", &cookies, "-nolisten", "tcp"]);
        let socket = format!("/tmp/.X11-unix/X{display}");
        wait_until("the X server", || Path::new(&socket).exists());
        this
    }

    fn wayland(mut self, program: &str, words: &[&str], socket: &str) -> Self {
        self.start(program, words);
        let path = self.folder.path().join(socket);
        wait_until("the compositor", || path.exists());
        self.set("WAYLAND_DISPLAY", socket);
        self
    }

    pub fn sway() -> Self {
        let mut this = Self::new();
        this.set("WLR_BACKENDS", "headless");
        this.set("WLR_LIBINPUT_NO_DEVICES", "1");
        this.set("WLR_RENDERER", "pixman");
        this.set("XDG_CURRENT_DESKTOP", "sway");
        let config = this.folder.path().join("config");
        std::fs::write(&config, "xwayland disable\n").unwrap();
        let config = config.to_str().unwrap().to_owned();
        this.wayland("sway", &["-c", &config], "wayland-1")
    }

    /// KWin looks for the program that connects in the desktop files.
    pub fn kde(with_file: bool) -> Self {
        let mut this = Self::new();
        let data = this.folder.path().join("data");
        let files = data.join("applications");
        std::fs::create_dir_all(&files).unwrap();
        if with_file {
            let text = include_str!("../../system/keyrx-apps.desktop");
            assert!(text.contains("Exec=/usr/bin/keyrx "));
            let text = text.replace("/usr/bin/keyrx ", &format!("{KEYRX} "));
            std::fs::write(files.join("keyrx-apps.desktop"), text).unwrap();
        }
        // KDE knows only programs that are in its menu.
        let menus = this.folder.path().join("etc/menus");
        std::fs::create_dir_all(&menus).unwrap();
        let menu = "<Menu><Name>Applications</Name><DefaultAppDirs/>\
                    <Include><All/></Include></Menu>";
        std::fs::write(menus.join("applications.menu"), menu).unwrap();
        this.set("XDG_CONFIG_DIRS", menus.parent().unwrap().to_str().unwrap());
        let data = format!("{}:/usr/share", data.display());
        this.set("XDG_DATA_DIRS", &data);
        this.set("XDG_CURRENT_DESKTOP", "KDE");
        this.set("KWIN_COMPOSE", "Q");
        this.set("QT_QPA_PLATFORM", "wayland");
        let words = [
            "--",
            "kwin_wayland",
            "--virtual",
            "--socket",
            "kde",
            "--no-lockscreen",
        ];
        this.wayland("dbus-run-session", &words, "kde")
    }

    pub fn gnome() -> Self {
        let mut this = Self::new();
        this.set("XDG_CURRENT_DESKTOP", "ubuntu:GNOME");
        let words = [
            "--",
            "mutter",
            "--headless",
            "--wayland",
            "--no-x11",
            "--wayland-display",
            "gnome",
        ];
        this.wayland("dbus-run-session", &words, "gnome")
    }

    /// Opens a window of a program with this class, and waits until the program
    /// has started: it runs a command inside then.
    pub fn window(&mut self, class: &str) -> usize {
        let (start, runs) = (Instant::now(), self.folder.path().join(class));
        let which = self.terminal(class, &format!("touch {}; sleep 600", runs.display()));
        wait_until(&format!("the program of {class}"), || runs.exists());
        std::fs::remove_file(&runs).unwrap();
        println!("the program of {class} took {:?} to start", start.elapsed());
        which
    }

    /// One that does not say whose it is, on X11.
    pub fn window_without_a_name(&mut self) -> usize {
        let which = self.window("Nameless");
        let words = "search --sync --class Nameless set_window --class";
        let words: Vec<&str> = words.split(' ').chain([""]).collect();
        self.start("xdotool", &words);
        which
    }

    fn terminal(&mut self, class: &str, inside: &str) -> usize {
        let is_x11 = self.env.iter().any(|(name, _)| name == "DISPLAY");
        if is_x11 {
            // The first name is the program's, and not the one that counts.
            let words = ["-name", "instance", "-class", class, "-T", TITLE];
            let inside = ["-e", "sh", "-c", inside];
            return self.start("xterm", &[&words[..], &inside].concat());
        }
        let class = format!("--app-id={class}");
        let title = format!("--title={TITLE}");
        self.start("foot", &[&class, &title, "sh", "-c", inside])
    }

    pub fn close(&mut self, which: usize) {
        self.running[which].kill().unwrap();
        self.running[which].wait().unwrap();
    }

    /// To the desktop itself, also when another program started it.
    pub fn signal(&self, signal: Signal) {
        let id = self.running[0].id();
        let children = std::fs::read_to_string(format!("/proc/{id}/task/{id}/children"));
        let name = std::fs::read_to_string(format!("/proc/{id}/comm")).unwrap();
        let children = children.unwrap_or_default();
        let is_ours = |child: &&str| {
            let name = std::fs::read_to_string(format!("/proc/{child}/comm"));
            name.is_ok_and(|n| n.starts_with("kwin") || n.starts_with("mutter"))
        };
        let child = children.split_whitespace().find(is_ours);
        let id = match child {
            Some(child) if name.starts_with("dbus") => child.parse().unwrap(),
            _ => id.cast_signed(),
        };
        kill(Pid::from_raw(id), signal).unwrap();
    }

    /// The same for later.
    pub fn watcher(&self) -> impl Fn() -> Watcher {
        let env = self.env.clone();
        move || Watcher::start(&env)
    }

    pub fn watch(&self) -> Watcher {
        Watcher::start(&self.env)
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        if self
            .running
            .first_mut()
            .is_some_and(|d| matches!(d.try_wait(), Ok(None)))
        {
            self.signal(Signal::SIGKILL);
        }
        for program in self.running.iter_mut().rev() {
            let _ = program.kill();
            let _ = program.wait();
        }
    }
}

/// `keyrx apps --show`.
pub struct Watcher {
    program: Child,
    lines: Receiver<String>,
    said: Vec<String>,
}

impl Watcher {
    pub fn start(env: &[(String, String)]) -> Self {
        let mut program = Command::new(KEYRX);
        program.args(["apps", "--show"]).env_clear();
        program.envs(env.iter().map(|(n, v)| (n, v)));
        program.stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut program = program.spawn().unwrap();
        let out = BufReader::new(program.stdout.take().unwrap()).lines();
        let (say, lines) = channel();
        std::thread::spawn(move || out.map_while(Result::ok).all(|l| say.send(l).is_ok()));
        let said = Vec::new();
        Self {
            program,
            lines,
            said,
        }
    }

    #[track_caller]
    pub fn next(&mut self, seconds: u64) -> String {
        let line = self.lines.recv_timeout(Duration::from_secs(seconds));
        let line = line.unwrap_or_else(|why| panic!("{why}: nothing new after {:?}", self.said));
        self.said.push(line.clone());
        line
    }

    #[track_caller]
    pub fn hears(&mut self, wanted: &str) {
        let start = Instant::now();
        self.hears_within(wanted, NAMED);
        println!("{wanted} after {:?}", start.elapsed());
    }

    /// Something else may come before it: windows do not close and open at once.
    #[track_caller]
    pub fn hears_within(&mut self, wanted: &str, seconds: u64) {
        while self.next(seconds) != wanted {}
    }

    pub fn said(&self) -> Vec<String> {
        self.said.clone()
    }

    /// Waits until it ends by itself, and returns its complaint.
    pub fn ends(&mut self) -> String {
        wait_until("the end of keyrx apps", || {
            self.program.try_wait().unwrap().is_some()
        });
        assert!(!self.program.wait().unwrap().success());
        let mut error = String::new();
        let mut pipe = self.program.stderr.take().unwrap();
        pipe.read_to_string(&mut error).unwrap();
        error
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        let _ = self.program.kill();
        let _ = self.program.wait();
    }
}
