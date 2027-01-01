//! A draft is a single-use capability bound to this server and the reviewed bytes.
//! Only the bundled offline editor receives the plan. The page gets a receipt.
use keyrx_settings::Review;
use serde_json::{json, Value};
use std::cell::RefCell;
#[cfg(target_os = "macos")]
use std::io::Write;
#[cfg(target_os = "macos")]
use std::process::{Command, Stdio};

#[derive(Default)]
pub struct Editor {
    pending: RefCell<Option<Review<Value>>>,
}

impl Editor {
    #[cfg(target_os = "macos")]
    pub fn call(&self, path: &str, input: &[u8]) -> Value {
        self.handle(path, input, offline).unwrap_or_else(|| {
            json!({
                "error":"確認が失効したか処理に失敗しました。保存結果を読み直してください。"
            })
        })
    }

    fn handle(
        &self,
        path: &str,
        input: &[u8],
        run: impl FnOnce(&str, &[u8]) -> Option<Value>,
    ) -> Option<Value> {
        let last = self.pending.take();
        match path {
            "/state" => run(path, b"{}"),
            "/draft" => {
                let mut response = run(path, input)?;
                if let Some(plan) = response.as_object_mut()?.remove("plan") {
                    let (ticket, review) = Review::issue(plan).ok()?;
                    response["ticket"] = json!(ticket);
                    self.pending.replace(Some(review));
                }
                Some(response)
            }
            "/save" => {
                let plan = last?.consume(input)?;
                run(path, &serde_json::to_vec(&plan).ok()?)
            }
            _ => None,
        }
    }
}

#[cfg(target_os = "macos")]
fn offline(path: &str, data: &[u8]) -> Option<Value> {
    let exe = std::env::current_exe().ok()?;
    let script = exe.parent()?.parent()?.join("Resources/editor.py");
    let mut child = Command::new("/opt/homebrew/opt/python@3.11/bin/python3.11")
        .args(["-I", "-B"])
        .arg(script)
        .arg(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let sent = child.stdin.take()?.write_all(data);
    let out = child.wait_with_output().ok()?;
    sent.ok()?;
    if !out.status.success() {
        return None;
    }
    serde_json::from_slice(&out.stdout).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_last_reviewed_plan_can_be_saved_once() {
        let editor = Editor::default();
        let draft = || {
            editor
                .handle("/draft", b"{}", |_, _| Some(json!({"plan": 42})))
                .unwrap()
        };
        let first = draft();
        assert!(first.get("plan").is_none());
        draft();
        let save = |v: &Value| {
            editor.handle(
                "/save",
                v["ticket"].as_str().unwrap().as_bytes(),
                |_, input| serde_json::from_slice(input).ok(),
            )
        };
        assert!(save(&first).is_none());
        let last = draft();
        assert_eq!(save(&last), Some(json!(42)));
        assert!(save(&last).is_none());
        let last = draft();
        editor.handle("/state", b"", |_, _| None);
        assert!(save(&last).is_none());
    }
}
