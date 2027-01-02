//! Keep the source on this side of the capability. The page may propose rule
//! changes, never a file name, a replacement document or executable script.
use super::{fault, inspect, lock, Ask, Consent, Path, PathBuf, Result, Value, Viewer};
use serde_json::json;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};

const STALE: &str =
    "編集中に設定が変わりました。保存せずに中止しました。ファイルを確認し直してください。";
const MAX: u64 = 1024 * 1024;

#[derive(Default)]
pub(super) struct Drafts {
    newest: u64,
    current: Option<keyrx_settings::Review<Draft>>,
}
struct Draft {
    attempt: u64,
    revision: u64,
    path: PathBuf,
    before: String,
    after: String,
    restore: Option<usize>,
}

fn regular(path: &Path) -> Result<()> {
    let meta = fs::symlink_metadata(path).map_err(fault)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Err(fault("リンクは編集できません。"));
        }
    }
    if !meta.is_file() {
        return Err(fault("通常のファイルだけ編集できます。"));
    }
    Ok(())
}

pub(super) fn read(path: &Path) -> Result<String> {
    read_limit(path, MAX)
}

fn read_limit(path: &Path, limit: u64) -> Result<String> {
    regular(path)?;
    let mut text = String::new();
    File::open(path)
        .map_err(fault)?
        .take(limit + 1)
        .read_to_string(&mut text)
        .map_err(fault)?;
    if text.len() as u64 > limit {
        return Err(fault("ファイルが大きすぎます。"));
    }
    Ok(text)
}

pub(super) fn guard(folder: &Path) -> Result<File> {
    let path = folder.join(".keyrx-editor.lock");
    if path.exists() {
        regular(&path)?
    }
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
        .map_err(fault)?;
    file.try_lock()
        .map_err(|_| fault("別の画面が保存中です。"))?;
    Ok(file)
}

pub(super) fn put(path: &Path, text: &str, was: Option<&str>) -> Result<()> {
    put_limit(path, text, was, MAX)
}

fn put_limit(path: &Path, text: &str, was: Option<&str>, limit: u64) -> Result<()> {
    if text.len() as u64 > limit {
        return Err(fault("ファイルが大きすぎます。"));
    }
    let mut random = [0; 8];
    getrandom::getrandom(&mut random).map_err(fault)?;
    let tmp = path.with_file_name(format!(".{:016x}.new", u64::from_ne_bytes(random)));
    let mut how = OpenOptions::new();
    how.create_new(true).write(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut how, 0o600);
    let mut file = how.open(&tmp).map_err(fault)?;
    let result = (|| {
        file.write_all(text.as_bytes()).map_err(fault)?;
        file.sync_all().map_err(fault)?;
        drop(file);
        if let Some(was) = was {
            if read_limit(path, limit)? != was {
                return Err(fault(STALE));
            }
        } else if path.exists() {
            regular(path)?
        }
        fs::rename(&tmp, path).map_err(fault)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
fn backup(path: &Path) -> PathBuf {
    path.with_extension("keyrx-backup")
}

// Keep the existing plain-text backup for old installations. Publish a
// complete archive of the previous five distinct states first. If either
// later replacement fails, the old backup is still reachable. Never accept
// a path from the page, including for an older generation.
const GENERATIONS: usize = 5;
const HISTORY_LIMIT: u64 = 6 * MAX * GENERATIONS as u64 + 64;

fn history(path: &Path, current: &str) -> Result<Vec<String>> {
    let latest = backup(path);
    let archive = path.with_extension("keyrx-history");
    let mut versions = Vec::new();
    if latest.try_exists().map_err(fault)? {
        versions.push(read(&latest)?);
    }
    if archive.try_exists().map_err(fault)? {
        let data = read_limit(&archive, HISTORY_LIMIT)?;
        let past: Vec<String> = serde_json::from_str(&data).map_err(fault)?;
        if past.len() > GENERATIONS || past.iter().any(|s| s.len() as u64 > MAX) {
            return Err(fault(STALE));
        }
        for value in past {
            if !versions.contains(&value) {
                versions.push(value);
            }
        }
    }
    versions.retain(|s| s != current);
    versions.truncate(GENERATIONS);
    Ok(versions)
}

fn generation(path: &Path, current: &str, n: usize) -> Result<String> {
    history(path, current)?
        .into_iter()
        .nth(n)
        .ok_or_else(|| fault("指定した世代のバックアップがありません。"))
}

fn preserve(path: &Path, current: &str) -> Result<()> {
    let previous = history(path, current)?;
    if !previous.is_empty() {
        let archive = path.with_extension("keyrx-history");
        let data = serde_json::to_string(&previous).map_err(fault)?;
        put_limit(&archive, &data, None, HISTORY_LIMIT)?;
    }
    if read(path)? != current {
        return Err(fault(STALE));
    }
    put(&backup(path), current, None)
}

fn plain(s: &str) -> &str {
    s.strip_prefix('\u{feff}').unwrap_or(s)
}

fn change(before: &str, data: &str) -> Result<String> {
    let changes: Value = serde_json::from_str(data).map_err(fault)?;
    let list = changes
        .as_array()
        .filter(|l| !l.is_empty() && l.len() <= 128)
        .ok_or_else(|| fault("変更がありません。"))?;
    if list.iter().any(|v| v["what"] != "rule") {
        return Err(fault("キーの決まりだけを編集できます。"));
    }
    let edited = keyrx_web::edit(plain(before), data).map_err(fault)?;
    let value: Value = serde_json::from_str(&edited).map_err(fault)?;
    if value.get("removed") != Some(&json!([])) {
        return Err(fault("コメントも消えるため変更を中止しました。"));
    }
    let text = value
        .get("text")
        .and_then(Value::as_str)
        .ok_or_else(|| fault("差分を確認できません。"))?;
    Ok(if before.starts_with('\u{feff}') {
        format!("\u{feff}{text}")
    } else {
        text.to_owned()
    })
}

impl Draft {
    #[cfg(test)]
    fn commit(&self) -> Result<()> {
        let folder = self.path.parent().ok_or_else(|| fault(STALE))?;
        let _lock = guard(folder)?;
        self.write()
    }

    fn write(&self) -> Result<()> {
        if read(&self.path)? != self.before {
            return Err(fault(STALE));
        }
        if let Some(index) = self.restore {
            if generation(&self.path, &self.before, index)? != self.after {
                return Err(fault(STALE));
            }
        }
        preserve(&self.path, &self.before)?;
        put(&self.path, &self.after, Some(&self.before))
    }
}

impl Viewer {
    fn source(&self, revision: u64) -> Result<(PathBuf, String)> {
        if self.lease.busy() {
            return Err(fault("先にキーの確認を終了してください。"));
        }
        let mut client = (self.connect)().map_err(fault)?;
        let live = inspect(&mut client, Ask::Inspect)?.ok_or_else(|| fault(STALE))?;
        let shown = lock(&self.shown);
        let target = shown.at(revision)?;
        let name = target.file.as_deref().ok_or_else(|| fault(STALE))?;
        let path = self.folder.join(name);
        if name.contains(['/', '\\', ':'])
            || path.parent() != Some(self.folder.as_path())
            || !keyrx_host::load::editable(&path)
            || live.from_backup && live.source_file.as_deref() != Some(name)
            || !live.from_backup && Path::new(&live.path) != path
            || target.loaded_ms != Some(live.loaded_ms)
            || target.expected.as_ref() != Some(&live.profile)
        {
            return Err(fault("編集できるのは表示中の通常の設定ファイルだけです。"));
        }
        Ok((path, live.text))
    }

    pub(super) fn cancel_edit(&self, id: u64) {
        let mut drafts = lock(&self.editor);
        drafts.newest = drafts.newest.max(id);
        if drafts
            .current
            .as_ref()
            .is_some_and(|d| d.plan().attempt == id)
        {
            drafts.current = None;
        }
    }

    pub(super) fn draft(&self, id: u64, revision: u64, data: &str) -> Result<Value> {
        let mut drafts = lock(&self.editor);
        if id <= drafts.newest {
            return Err(fault(STALE));
        }
        drafts.newest = id;
        drafts.current = None;
        let (path, live) = self.source(revision)?;
        let before = read(&path)?;
        let restore = match data {
            "restore" => Some(0),
            "restore:2" => Some(1),
            "restore:3" => Some(2),
            "restore:4" => Some(3),
            "restore:5" => Some(4),
            _ => None,
        };
        let after = if let Some(index) = restore {
            generation(&path, &before, index)?
        } else {
            let old = keyrx_web::keymap_of(plain(&before)).map_err(fault)?;
            let active = keyrx_web::keymap_of(&live).map_err(fault)?;
            if keyrx_web::changes(&active, &old).map_err(fault)? != "[]" {
                return Err(fault(STALE));
            }
            change(&before, data)?
        };
        if before == after {
            return Err(fault("変更がありません。"));
        }
        let notes = keyrx_web::notes(plain(&after)).map_err(fault)?;
        let (ticket, review) = keyrx_settings::Review::issue(Draft {
            attempt: id,
            revision,
            path,
            before,
            after,
            restore,
        })
        .map_err(fault)?;
        let plan = review.plan();
        let result = json!({"ticket":ticket,"before":plan.before,"after":plan.after,"backup":backup(&plan.path),"notes":serde_json::from_str::<Value>(&notes).map_err(fault)?});
        drafts.current = Some(review);
        Ok(result)
    }

    pub(super) fn save(&self, id: u64, revision: u64, ticket: &str) -> Result<Value> {
        let mut drafts = lock(&self.editor);
        let draft = drafts
            .current
            .as_ref()
            .filter(|r| r.matches(ticket.as_bytes()))
            .map(keyrx_settings::Review::plan)
            .filter(|d| d.attempt == id && d.revision == revision)
            .ok_or_else(|| fault(STALE))?;
        let granted = self
            .saves_until
            .is_some_and(|until| std::time::Instant::now() < until);
        if !granted && self.consent.request(Consent::Save, id, revision)?.is_none() {
            return Ok(json!({"waiting":true}));
        }
        if self.source(revision)?.0 != draft.path {
            return Err(fault(STALE));
        }
        let mut client = (self.connect)().map_err(fault)?;
        let now = super::status(&mut client)?;
        if now.mode != keyrx_host::protocol::Mode::Remapping
            || now.recording
            || now.trial_seconds_left.is_some()
            || now.session != keyrx_host::protocol::Presence::Present
        {
            return Err(fault(
                "変換中に保存してください。試用や記録中は保存できません。",
            ));
        }
        let request = {
            let shown = lock(&self.shown);
            let target = shown.at(revision)?;
            Ask::ApplyEdit {
                file: target.file.clone().ok_or_else(|| fault(STALE))?,
                expected: target.expected.clone().ok_or_else(|| fault(STALE))?,
                loaded_ms: target.loaded_ms.ok_or_else(|| fault(STALE))?,
                sha256: keyrx_host::load::reviewed_digest(draft.after.as_bytes()),
            }
        };
        let plan = drafts
            .current
            .take()
            .and_then(|r| r.consume(ticket.as_bytes()))
            .ok_or_else(|| fault(STALE))?;
        let _lock = guard(&self.folder)?;
        plan.write()?;
        *lock(&self.preview) = None;
        // Never retry a write on a lost reply. Distinguish persistence and
        // live application, including a failure to keep the next startup copy.
        match super::ask(&mut client, request) {
            Ok(super::Answer::Done) => Ok(json!({"saved":true, "applied":true})),
            Err(error) => Ok(json!({"saved":true, "apply_error":error})),
            _ => Ok(json!({"saved":true, "apply_error":fault("反映を確認できません。")})),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const SOURCE:&str="\u{feff}# notes\r\nversion = 1\r\n[[keyboard]]\r\nmatch = \"*\"\r\n[keyboard.keys]\r\nB = \"Enter\" # keep this\r\n";
    fn request(now: Value) -> String {
        json!([{"what":"rule","match":"*","key":"B","was":{"do":"keys","keys":["Enter"]},"now":now}]).to_string()
    }
    #[test]
    fn no_rewrite_on_comment_loss_unknown_syntax_or_bad_key() {
        let data = request(json!({"do":"keys","keys":["Right"]}));
        assert_eq!(
            change(SOURCE, &data).unwrap(),
            SOURCE.replace("Enter", "Right")
        );
        assert!(change(SOURCE, &request(Value::Null)).is_err());
        assert!(change(SOURCE, &request(json!({"do":"keys","keys":["Unknown"]}))).is_err());
        assert!(change(&format!("{SOURCE}future = {{other = 1}}"), &data).is_err());
    }
    #[test]
    fn same_folder_writers_serialize_and_external_changes_survive() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("daily");
        fs::write(&path, SOURCE).unwrap();
        let draft = Draft {
            path: path.clone(),
            revision: 1,
            attempt: 1,
            before: SOURCE.to_owned(),
            after: SOURCE.replace("Enter", "Left"),
            restore: None,
        };
        let busy = guard(folder.path()).unwrap();
        assert!(draft.commit().is_err());
        drop(busy);
        draft.commit().unwrap();
        assert_eq!(read(&backup(&path)).unwrap(), SOURCE);
        assert!(draft.commit().is_err());
        assert_eq!(read(&path).unwrap(), draft.after);
        let undo = Draft {
            before: draft.after,
            after: draft.before,
            restore: Some(0),
            ..draft
        };
        fs::write(backup(&path), "external").unwrap();
        assert!(undo.commit().is_err());
        assert_eq!(read(&path).unwrap(), undo.before);
    }
    #[test]
    fn interrupted_backup_and_failed_main_replace_keep_all_five_choices() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("profile");
        for n in 1..=7 {
            fs::write(&path, n.to_string()).unwrap();
            preserve(&path, &n.to_string()).unwrap();
        }
        let previous = ["6", "5", "4", "3", "2"];
        assert_eq!(history(&path, "7").unwrap(), previous);
        // Repeating after an interruption must not push out any generation.
        preserve(&path, "7").unwrap();
        assert_eq!(history(&path, "7").unwrap(), previous);
        fs::write(&path, "8").unwrap();
        assert_eq!(generation(&path, "8", 4).unwrap(), "3");
        let archive = path.with_extension("keyrx-history");
        fs::rename(&archive, folder.path().join("saved")).unwrap();
        fs::create_dir(&archive).unwrap();
        assert!(preserve(&path, "8").is_err());
        assert_eq!(read(&backup(&path)).unwrap(), "7");
        assert_eq!(read(&path).unwrap(), "8");
    }

    #[cfg(unix)]
    #[test]
    fn never_follow_link_for_either_file() {
        let folder = tempfile::tempdir().unwrap();
        let real = folder.path().join("real");
        let link = folder.path().join("link");
        fs::write(&real, SOURCE).unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert!(read(&link).is_err());
        assert!(put(&link, "no", None).is_err());
        assert_eq!(read(&real).unwrap(), SOURCE);
    }
}
