//! Hardware descriptions stay local. IDs are opaque instance tokens, never
//! VID/PID guesses. Only a confirmed geometry is persisted, separately from rules.
use super::{editor, fault, lock, Result, Viewer};
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc, Mutex,
};
use std::time::Instant;

/// Waits on a thread of its own until the keys of one row were pressed on the
/// keyboard with this handle, for as long as the second argument says so.
pub type Collect = fn(String, &dyn Fn() -> bool) -> Option<Vec<String>>;

/// The keyboards of this computer. Each system has its own way to them.
pub trait Boards: Send + Sync {
    /// Objects with `id`, `label` and `handle`; see [`present`].
    fn devices(&self) -> Value;
    /// `None`: no way to hear the keys of one keyboard only.
    fn collect(&self) -> Option<Collect>;
}

/// Those of Windows; on the other systems an example.
pub(super) struct Here;

#[cfg(windows)]
impl Boards for Here {
    fn devices(&self) -> Value {
        crate::windows::keyboard::devices()
    }
    fn collect(&self) -> Option<Collect> {
        Some(|handle, live| crate::windows::keyboard::collect(handle, live))
    }
}

#[cfg(not(windows))]
impl Boards for Here {
    fn devices(&self) -> Value {
        json!([{"id":"sample","label":"仮想 JIS","handle":"test"}])
    }
    fn collect(&self) -> Option<Collect> {
        Some(|_, _| None)
    }
}

struct Session {
    id: u64,
    cancel: Arc<AtomicBool>,
    row: mpsc::Receiver<Option<Vec<String>>>,
}
impl Drop for Session {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
    }
}

#[derive(Default)]
pub(super) struct Layouts {
    session: Mutex<Option<Session>>,
    previous: Mutex<Option<String>>,
    // Evidence only for the current viewer. Never persist or reuse a handle.
    confirmed: Mutex<Option<Value>>,
}
impl Layouts {
    pub(super) fn cancel(&self, id: u64) {
        let mut s = lock(&self.session);
        if s.as_ref().is_some_and(|s| s.id == id) {
            *s = None;
        }
    }
}

fn valid(value: &Value) -> bool {
    let Some(rows) = value["rows"].as_array() else {
        return false;
    };
    let mut keys = std::collections::HashSet::new();
    let names = serde_json::from_str::<Value>(&keyrx_web::key_names()).unwrap_or_default();
    let number = |v: &Value, a: f64, b: f64| v.as_f64().is_some_and(|n| (a..=b).contains(&n));
    value.as_object().is_some_and(|o| o.len() == 3)
        && matches!(
            value["kind"].as_str(),
            Some("jis" | "us" | "compact" | "custom")
        )
        && value["id"].as_str().is_some_and(|s| {
            s.is_empty()
                || s == "sample"
                || (s.len() == 16 && s.chars().all(|c| c.is_ascii_hexdigit()))
        })
        && !rows.is_empty()
        && rows.len() <= 16
        && rows.iter().all(|row| {
            row.as_array().is_some_and(|row| {
                !row.is_empty()
                    && row.len() <= 40
                    && row.iter().all(|c| {
                        let Some(key) = c[0].as_str() else {
                            return false;
                        };
                        c.as_array().is_some_and(|a| a.len() == 4)
                            && (key == "gap"
                                || key == "Fn"
                                || names.as_array().is_some_and(|n| n.contains(&c[0]))
                                    && keys.insert(key))
                            && number(&c[1], 0.4, 10.)
                            && number(&c[2], 0., 8.)
                            && (c[3] == false || key == "Enter" && c[3] == true)
                    })
            })
        })
        && !keys.is_empty()
}

// A path token can be reused after unplugging. For an explicit selection
// also require the original handle, label and a unique entry in a fresh list.
fn present(list: &Value, board: &Value) -> bool {
    let Some(handle) = board["handle"].as_str().filter(|s| !s.is_empty()) else {
        return false;
    };
    let Some(devices) = list.as_array() else {
        return false;
    };
    let mut matches = devices.iter().filter(|d| d["handle"] == handle);
    matches.next() == Some(board) && matches.next().is_none()
}

impl Layouts {
    fn confirmed(&self, saved: Option<&Value>, list: &Value) -> bool {
        let mut confirmed = lock(&self.confirmed);
        if let Some(board) = confirmed.as_ref() {
            if saved.is_some_and(|s| s["id"] == board["id"]) && present(list, board) {
                return true;
            }
            *confirmed = None;
        }
        false
    }
}

impl Viewer {
    pub(super) fn layout(&self, path: &str, id: u64, data: &str) -> Result<Value> {
        let file = self.folder.join(".keyrx-layout.json");
        match path {
            "/layouts" => {
                *lock(&self.layouts.previous) = None;
                let exists = file.try_exists().map_err(fault)?;
                let text = if exists {
                    editor::read(&file)?
                } else {
                    String::new()
                };
                let value = serde_json::from_str::<Value>(&text).ok().filter(valid);
                let corrupt = exists && value.is_none();
                if !corrupt {
                    *lock(&self.layouts.previous) = Some(text);
                }
                let list = self.boards.devices();
                let confirmed = self.layouts.confirmed(value.as_ref(), &list);
                Ok(json!({"devices":list,"saved":value,"native":cfg!(windows),
                    "corrupt":corrupt,"confirmed":confirmed}))
            }
            "/layout" => {
                let mut value: Value = serde_json::from_str(data).map_err(fault)?;
                let selected = value.as_object_mut().and_then(|v| v.remove("selected"));
                if !valid(&value) {
                    return Err(fault("物理配列を確認してください。"));
                }
                let binding = value.get("id").and_then(Value::as_str);
                let current = match &selected {
                    None => binding == Some(""),
                    Some(board) => {
                        binding != Some("")
                            && binding == board["id"].as_str()
                            && present(&self.boards.devices(), board)
                    }
                };
                if !current {
                    return Err(fault(
                        "機器の接続が変わりました。配列を開き直して対象を選んでください。",
                    ));
                }
                let _lock = editor::guard(&self.folder)?;
                let mut previous = lock(&self.layouts.previous);
                let old = previous
                    .as_deref()
                    .ok_or_else(|| fault("配列を確認してください。"))?;
                if old.is_empty() && file.exists() {
                    return Err(fault("別の画面が保存しました。開き直してください。"));
                }
                let text = value.to_string();
                editor::put(&file, &text, (!old.is_empty()).then_some(old))?;
                *previous = Some(text);
                *lock(&self.layouts.confirmed) = selected;
                Ok(json!({"ok":true}))
            }
            "/register" => {
                let board: Value = serde_json::from_str(data).map_err(fault)?;
                let Some(collect) = self.boards.collect() else {
                    return Err(fault(
                        "この OS では、順に押す登録は使えません。「＋ 手動追加」で追加してください。",
                    ));
                };
                let list = self.boards.devices();
                if !present(&list, &board) {
                    return Err(fault(
                        "機器の接続が変わりました。配列を開き直して対象を選んでください。",
                    ));
                }
                let handle = board
                    .get("handle")
                    .and_then(Value::as_str)
                    .ok_or_else(|| fault("機器を選んでください。"))?
                    .to_owned();
                self.try_keys(id)?;
                let (tx, rx) = mpsc::channel();
                let cancel = Arc::new(AtomicBool::new(false));
                let stop = cancel.clone();
                let alive = self.lease.alive(id);
                let start = Instant::now();
                std::thread::spawn(move || {
                    let row = collect(handle, &|| {
                        !stop.load(Ordering::Acquire) && alive() && start.elapsed().as_secs() < 58
                    });
                    let _ = tx.send(row);
                });
                *lock(&self.layouts.session) = Some(Session {
                    id,
                    cancel,
                    row: rx,
                });
                Ok(json!({"ok":true}))
            }
            _ => {
                let mut session = lock(&self.layouts.session);
                let active = session
                    .as_ref()
                    .filter(|s| s.id == id)
                    .ok_or_else(|| fault("登録は終了しました。"))?;
                self.lease.renew(id)?;
                let result = match active.row.try_recv() {
                    Err(mpsc::TryRecvError::Empty) => return Ok(json!({"waiting":true})),
                    Ok(Some(keys)) => Ok(json!({"row":keys})),
                    _ => Err(fault("登録を中止しました。この行は追加されません。")),
                };
                *session = None;
                self.lease.end(id);
                result
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn continuity_needs_the_original_entry_and_a_unique_current_handle() {
        let a = json!({"id":"aaaa","label":"generic","handle":"1"});
        let b = json!({"id":"bbbb","label":"generic","handle":"2"});
        let swapped = json!({"id":"bbbb","label":"generic","handle":"1"});
        let replugged = json!({"id":"aaaa","label":"generic","handle":"3"});
        let saved = json!({"id":"aaaa"});
        for changed in [
            json!([]),
            json!([b]),
            json!([swapped]),
            json!([a, swapped]),
            json!([replugged]),
        ] {
            let state = Layouts::default();
            *lock(&state.confirmed) = Some(a.clone());
            assert!(state.confirmed(Some(&saved), &json!([a])));
            assert!(state.confirmed(Some(&saved), &json!([b, a])));
            assert!(!state.confirmed(Some(&saved), &changed));
            assert!(!state.confirmed(Some(&saved), &json!([a])));
        }
    }
}
