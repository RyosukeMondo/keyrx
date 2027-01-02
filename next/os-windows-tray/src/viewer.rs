//! Only fixed questions and structured edits. No file name, profile or
//! service command ever comes from the browser. Read the service and the
//! current file separately so failed changes cannot pose as loaded rules.
mod approval;
mod editor;
mod layouts;
mod lease;
use approval::Approval;
pub use approval::Cancellation;
pub use layouts::{Boards, Collect};
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

use keyrx_host::client::Client;
use keyrx_host::protocol::{Answer, Ask, Body, Fault, FaultKind, Inspection, Status};
use serde_json::{json, Value};

use lease::{lock, Lease};

/// Actions requiring separate consent when the service has more rights.
#[derive(Clone, Copy, PartialEq)]
pub enum Consent {
    Save,
    Reload,
    Try,
}

type Result<T> = std::result::Result<T, Fault>;

fn fault(reason: impl ToString) -> Fault {
    Fault::new(FaultKind::NoService, reason.to_string())
}

fn ask(client: &mut Client, ask: Ask) -> Result<Answer> {
    match client.ask(ask).map_err(fault)?.body {
        Body::Ok(answer) => Ok(answer),
        Body::Error(error) => Err(error),
    }
}

fn status(client: &mut Client) -> Result<Status> {
    match ask(client, Ask::Status)? {
        Answer::Status(status) => Ok(status),
        _ => Err(fault("状態を確認できませんでした。")),
    }
}

fn inspect(client: &mut Client, ask_for: Ask) -> Result<Option<Box<Inspection>>> {
    match ask(client, ask_for)? {
        Answer::Inspection { live } => Ok(live),
        _ => Err(fault("設定を確認できませんでした。")),
    }
}

/// Watch the main file, including atomic replaces. Recheck periodically as
/// well for imported files and editors which preserve modification times.
struct Preview {
    path: PathBuf,
    stamp: Option<(SystemTime, u64)>,
    at: Instant,
    result: Result<Option<Box<Inspection>>>,
}

/// Bind a reload to the exact source last shown in this tab. The browser
/// supplies only a revision, never a path or a choice of service command.
#[derive(PartialEq)]
struct Target {
    recovery: Option<u64>,
    file: Option<String>,
    expected: Option<String>,
    loaded_ms: Option<u64>,
}

#[derive(Default)]
struct Shown {
    revision: u64,
    target: Option<Target>,
}

impl Shown {
    fn update(&mut self, target: Option<Target>) -> u64 {
        if self.target != target {
            self.revision = self.revision.saturating_add(1);
            self.target = target;
        }
        self.revision
    }

    fn at(&self, revision: u64) -> Result<&Target> {
        let Some(target) = self.target.as_ref().filter(|_| revision == self.revision) else {
            return Err(fault(
                "表示後に設定が変わりました。ファイルを確認してください。",
            ));
        };
        Ok(target)
    }

    fn request(&self, revision: u64) -> Result<Ask> {
        let target = self.at(revision)?;
        Ok(Ask::Reload {
            recovery: target.recovery,
            file: target
                .file
                .clone()
                .ok_or_else(|| fault("元のファイルが見つかりません。"))?,
            expected: target.expected.clone(),
            loaded_ms: target.loaded_ms,
        })
    }
}

/// Platform safeguards around a reviewed edit, including undo. The page
/// cannot choose or remove the policy. A returned lock spans the replacement.
pub trait EditPolicy: Send + Sync {
    /// # Errors
    /// Refuse protected assignments or an unsafe destination.
    fn review(&self, path: &Path, before: &str, after: &str) -> std::result::Result<(), String>;
    /// # Errors
    /// Refuse if a native editor owns the layout or review is still pending.
    fn lock(&self, path: &Path) -> std::result::Result<std::fs::File, String>;
}

/// One instance per menu click, forgotten when the tab goes away.
pub struct Viewer {
    folder: PathBuf,
    connect: Box<dyn Fn() -> std::io::Result<Client> + Send + Sync>,
    consent: Approval,
    saves_until: Option<Instant>,
    preview: Mutex<Option<Preview>>,
    lease: Lease,
    shown: Mutex<Shown>,
    editor: Mutex<editor::Drafts>,
    layouts: layouts::Layouts,
    boards: Box<dyn Boards>,
    policy: Option<Box<dyn EditPolicy>>,
}

impl Viewer {
    pub fn new(
        folder: PathBuf,
        connect: impl Fn() -> std::io::Result<Client> + Send + Sync + 'static,
        consent: Option<impl Fn(Consent, Cancellation) -> bool + Send + Sync + 'static>,
    ) -> Self {
        Self {
            folder,
            connect: Box::new(connect),
            saves_until: None,
            consent: Approval::new(consent.map(|f| std::sync::Arc::new(f) as _)),
            preview: Mutex::default(),
            lease: Lease::default(),
            shown: Mutex::default(),
            editor: Mutex::default(),
            layouts: layouts::Layouts::default(),
            boards: Box::new(layouts::Here),
            policy: None,
        }
    }

    #[must_use]
    pub fn with_policy(mut self, policy: impl EditPolicy + 'static) -> Self {
        self.policy = Some(Box::new(policy));
        self
    }

    #[must_use]
    pub fn with_boards(mut self, boards: impl Boards + 'static) -> Self {
        self.boards = Box::new(boards);
        self
    }

    // Only the native menu can grant a bounded editing window. A web
    // request cannot create or extend it, or use it for a general reload.
    #[cfg(all(windows, feature = "viewer"))]
    pub(crate) fn allow_edits(&mut self) {
        self.saves_until = Some(Instant::now() + Duration::from_secs(600));
    }

    /// Authenticated POSTs only. No generic IPC bridge.
    #[must_use]
    pub fn call(&self, path: &str, attempt: u64, revision: u64) -> Value {
        self.handle(path, attempt, revision, "")
    }

    #[must_use]
    pub fn handle(&self, path: &str, attempt: u64, revision: u64, data: &str) -> Value {
        let result = match path {
            "/draft" => self.draft(attempt, revision, data),
            "/save" => self.save(attempt, revision, data),
            "/layouts" | "/layout" | "/register" | "/row" => self.layout(path, attempt, data),
            "/state" | "/preview" => self.state(path, revision),
            "/reload" if self.consent.raised() => self.confirm_reload(attempt, revision),
            "/reload" => self.state(path, revision),
            "/prepare" => self.prepare(attempt, revision),
            "/try" => self.try_keys(attempt),
            "/renew" => self.lease.renew(attempt),
            "/end" => {
                self.cancel_edit(attempt);
                self.layouts.cancel(attempt);
                self.consent.end(attempt);
                self.lease.end(attempt);
                Ok(json!({ "ok": true }))
            }
            _ => Err(fault("この操作はできません。")),
        };
        result.unwrap_or_else(|error| json!({ "error": error }))
    }

    fn confirm_reload(&self, attempt: u64, revision: u64) -> Result<Value> {
        lock(&self.shown).request(revision)?;
        if self
            .consent
            .request(Consent::Reload, attempt, revision)?
            .is_none()
        {
            return Ok(json!({"waiting": true}));
        }
        self.state("/reload", revision)
    }

    fn state(&self, action: &str, revision: u64) -> Result<Value> {
        let mut client = (self.connect)().map_err(fault)?;
        let mut failure = None;
        if action == "/reload" {
            failure = self.reload(&mut client, revision).err();
        }
        let live = inspect(&mut client, Ask::Inspect)?;
        let now = status(&mut client)?;
        let loaded = live.as_deref();
        let running = now.running.as_ref().or(now.returns.as_ref());
        if now.profile.as_deref() != loaded.map(|p| p.profile.as_str())
            || running.is_some_and(|r| loaded.is_none_or(|p| p.fingerprint != r.fingerprint))
        {
            return Err(fault("設定の切り替え中です。"));
        }
        let mut state = json!({
            "recoverable": now.recovery.is_some(), "mode": now.mode, "version": now.version, "trial": now.trial_seconds_left.is_some(),
            "present": now.session == keyrx_host::protocol::Presence::Present,
            "recording": now.recording, "live": live,
            "folder": self.folder, "held": now.keyboards_held,
            "raised": self.consent.raised(), "reload_error": failure,
            "rules_off": now.rules_off, "app_rules_off": now.app_rules_off,
        });
        let fields = state
            .as_object_mut()
            .ok_or_else(|| fault("表示の準備ができません。"))?;
        let target = self
            .disk(&mut client, loaded, fields, action != "/state")
            .unwrap_or_else(|error| {
                fields.insert("problem".into(), json!(error));
                loaded.map(|p| Target {
                    recovery: None,
                    file: None,
                    expected: Some(p.profile.clone()),
                    loaded_ms: Some(p.loaded_ms),
                })
            });
        let target = target.map(|target| Target {
            recovery: now.recovery,
            ..target
        });
        let revision = lock(&self.shown).update(target);
        fields.insert("revision".into(), json!(revision));
        Ok(state)
    }

    fn disk(
        &self,
        client: &mut Client,
        loaded: Option<&Inspection>,
        state: &mut serde_json::Map<String, Value>,
        force: bool,
    ) -> Result<Option<Target>> {
        let Some(path) = Self::target(&self.folder, client, loaded)? else {
            return Ok(None);
        };
        let stamp = path
            .metadata()
            .ok()
            .and_then(|m| Some((m.modified().ok()?, m.len())));
        let mut cache = lock(&self.preview);
        let fresh = cache.as_ref().is_some_and(|p| {
            path == p.path && stamp == p.stamp && p.at.elapsed() < Duration::from_secs(20)
        });
        state.insert("path".into(), json!(path));
        if (force || !fresh) && !self.lease.busy() {
            let file = filename(&path)?;
            let result = inspect(client, Ask::Preview { file });
            *cache = Some(Preview {
                path: path.clone(),
                stamp,
                at: Instant::now(),
                result,
            });
        }
        if let Some(preview) = cache.as_ref().filter(|p| p.path == path) {
            match &preview.result {
                Ok(read) => state.insert("disk".into(), json!(read)),
                Err(fault) => state.insert("problem".into(), json!(fault)),
            };
        }
        Ok(Some(Target {
            recovery: None,
            file: Some(filename(&path)?),
            expected: loaded.map(|p| p.profile.clone()),
            loaded_ms: loaded.map(|p| p.loaded_ms),
        }))
    }

    /// Never fall back to the first profile when a loaded file goes missing.
    fn target(
        folder: &Path,
        client: &mut Client,
        loaded: Option<&Inspection>,
    ) -> Result<Option<PathBuf>> {
        if let Some(live) = loaded {
            if !live.from_backup {
                return Ok(Some(PathBuf::from(&live.path)));
            }
            let Some(source) = live.source_file.as_deref() else {
                return Err(fault(if cfg!(target_os = "linux") {
                    "古い控えには元のファイル名がありません。端末で keyrx profiles list を実行し、keyrx profiles use 設定名 で試してください。正しい設定なら y を入力すると保存されます。"
                } else {
                    "古い控えには元のファイル名がありません。通常は PowerShell で cd \"$env:LOCALAPPDATA\\Programs\\keyrx\"、管理者版では管理者の PowerShell で cd \"$env:ProgramFiles\\keyrx\" を実行します。 .\\keyrx.exe profiles list を実行し、.\\keyrx.exe profiles use 設定名 で試してください。正しい設定なら y を入力すると保存されます。"
                }));
            };
            if filename(std::path::Path::new(source))? != source
                || source.contains(['/', '\\', ':'])
            {
                return Err(fault("元のファイル名が不正です。"));
            }
            let path = folder.join(source);
            if !path.is_file() {
                return Err(fault(format!(
                    "元のファイルが見つかりません。{}",
                    path.display()
                )));
            }
            return Ok(Some(path));
        }
        let Answer::Profiles { profiles } = ask(client, Ask::Profiles)? else {
            return Err(fault("設定一覧を取得できません。"));
        };
        if let Some(p) = profiles.first() {
            let name = format!("{}.{}", p.name, p.form);
            let file = folder.join(&name);
            let path = if file.is_file() {
                file
            } else {
                folder.join(&p.name)
            };
            return Ok(Some(path));
        }
        Ok(None)
    }

    fn reload(&self, client: &mut Client, revision: u64) -> Result<()> {
        let request = lock(&self.shown).request(revision)?;
        match ask(client, request)? {
            Answer::Done => Ok(()),
            _ => Err(fault("読み込み直しができませんでした。")),
        }
    }
}

/// Resolve the native menu commands exactly like the page, also without the
/// optional assets. No other profile is substituted for a missing source.
///
/// # Errors
///
/// When the service does not say what it uses.
#[cfg(any(windows, target_os = "linux"))]
pub fn menu_source(
    folder: &Path,
    client: &mut Client,
    recovery: Option<u64>,
) -> Result<Option<(PathBuf, Ask)>> {
    let loaded = inspect(client, Ask::Inspect)?;
    let Some(path) = Viewer::target(folder, client, loaded.as_deref())? else {
        return Ok(None);
    };
    let request = Ask::Reload {
        recovery,
        file: filename(&path)?,
        expected: loaded.as_ref().map(|p| p.profile.clone()),
        loaded_ms: loaded.as_ref().map(|p| p.loaded_ms),
    };
    Ok(Some((path, request)))
}

fn filename(path: &Path) -> Result<String> {
    path.file_name()
        .and_then(|s| s.to_str())
        .map(str::to_owned)
        .ok_or_else(|| fault("ファイル名を確認できません。"))
}

// Produced together by next/os-windows-tray/tools/daily.sh.
#[cfg(feature = "viewer")]
pub static ASSETS: &[(&str, &str, &[u8])] = &[
    (
        "/",
        "text/html; charset=utf-8",
        include_bytes!("../../app/dist-view/view.html"),
    ),
    (
        "/view.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../app/dist-view/view.js"),
    ),
    (
        "/view.css",
        "text/css; charset=utf-8",
        include_bytes!("../../app/dist-view/view.css"),
    ),
    (
        "/keyrx_web_bg.wasm",
        "application/wasm",
        include_bytes!("../../app/dist-view/keyrx_web_bg.wasm"),
    ),
];
