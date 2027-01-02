//! The same generation guard for manual reloads and immediate saves.
use super::{Answer, Answers, Fault, FaultKind, Order, Reason};
use std::sync::mpsc::channel;

impl Answers {
    pub(super) fn reload(
        &self,
        file: &str,
        expected: Option<String>,
        loaded_ms: Option<u64>,
        recovery: Option<u64>,
        reviewed: Option<&str>,
    ) -> Result<Answer, Fault> {
        let refused = || {
            Fault::new(
                FaultKind::Busy,
                "設定または動作状態が変わったため読み込み直せません。状態を確認し、試用やキーの確認を終了してからやり直してください。",
            )
        };
        let guard = self
            .wait(|reply| Order::BeforeReload(recovery, reply))?
            .ok_or_else(refused)?;
        if guard.expected != expected || guard.loaded_ms != loaded_ms {
            return Err(refused());
        }
        let found = self.profiles.exact(file)?;
        if !guard.allows(&found.full_path()) {
            return Err(refused());
        }
        let profile = if let Some(digest) = reviewed {
            self.profiles.reviewed(found, digest)?
        } else {
            self.profiles.read(found)?
        };

        // A slow read must not hold up a client trying to keep a trial.
        let kept = self.lock_kept();
        let (reply, answer) = channel();
        self.give(Order::Reload(guard, profile, reply))?;
        // A timeout here could leave an applied change with nobody to save it.
        let applied = answer.recv().map_err(|_| Reason::ServiceEnds)?;
        let applied = applied.ok_or_else(refused)?;
        kept.write(&applied).map_err(|mut fault| {
            fault.message = format!("reload applied, but {}", fault.message);
            fault
        })?;
        Ok(Answer::Done)
    }
}
