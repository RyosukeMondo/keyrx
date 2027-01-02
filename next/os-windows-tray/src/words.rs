//! Everything the sign says, in the language of Windows.

use keyrx_host::protocol::Mode;
use serde_json::Value;
use std::sync::LazyLock;

static MENU: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../settings/menu.json")).unwrap_or_default()
});

/// What the menus of all systems have, from the top. Each one leaves out what
/// does not exist or makes no sense there now.
pub fn order() -> impl Iterator<Item = &'static str> {
    let all = MENU.get("order").and_then(Value::as_array);
    all.into_iter().flatten().filter_map(Value::as_str)
}

/// The shared entries that Windows has.
#[must_use]
pub fn primary(toggle: Option<Entry>) -> Vec<Entry> {
    order()
        .filter_map(|id| match id {
            #[cfg(feature = "viewer")]
            "layout" => Some(Entry::ViewSettings),
            "pause" if toggle == Some(Entry::Pause) => toggle,
            "resume" if toggle == Some(Entry::Resume) => toggle,
            _ => None,
        })
        .collect()
}

/// English, or Japanese.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Words {
    pub japanese: bool,
}

/// The entries of the menu.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Entry {
    Pause,
    Resume,
    Reload(Option<u64>),
    #[cfg(feature = "viewer")]
    ViewSettings,
    OpenSettings,
    AtSignIn,
    /// Work in windows of an administrator, too.
    Raised,
    BackToYamy,
    EndYamy,
    Quit,
}

impl Words {
    #[must_use]
    pub const fn pick(self, english: &'static str, japanese: &'static str) -> &'static str {
        if self.japanese {
            japanese
        } else {
            english
        }
    }

    #[must_use]
    pub fn shared(self, id: &str) -> &'static str {
        MENU.get(id)
            .and_then(|labels| labels.get(self.pick("en", "ja")))
            .and_then(Value::as_str)
            .unwrap_or("KeyRx")
    }

    #[must_use]
    pub fn entry(self, entry: Entry) -> &'static str {
        match entry {
            Entry::Pause => self.shared("pause"),
            Entry::Resume => self.shared("resume"),
            Entry::Reload(Some(_)) => {
                self.pick("Reload settings and resume", "設定を読み込み直して再開")
            }
            Entry::Reload(None) => self.pick("Read the settings again", "設定を読み込み直す"),
            #[cfg(feature = "viewer")]
            Entry::ViewSettings => self.shared("layout"),
            Entry::OpenSettings => self.pick("Open the settings file", "設定ファイルを開く"),
            Entry::AtSignIn => self.pick("Start when I sign in", "サインイン時に始める"),
            Entry::Raised => self.pick(
                "Work in windows of an administrator, too",
                "管理者の画面でも使う",
            ),
            Entry::BackToYamy => self.pick("Go back to yamy", "yamy に戻す"),
            Entry::EndYamy => self.pick("End yamy and use keyrx", "yamy を終わらせて keyrx を使う"),
            Entry::Quit => self.pick("Quit keyrx", "keyrx を終了"),
        }
    }

    #[must_use]
    pub const fn yamy_runs(self) -> &'static str {
        self.pick(
            "yamy is running. Two programs cannot change the same keys.\n\n\
             End yamy and use keyrx now?\n\n\
             Nothing of yamy is deleted. \"Go back to yamy\" in the menu of keyrx starts it again.",
            "yamy が動いています。2つを同時には使えません。\n\n\
             yamy を終わらせて、keyrx を使い始めますか?\n\n\
             yamy のファイルは消しません。keyrx のメニューの「yamy に戻す」で、いつでも戻せます。",
        )
    }

    #[must_use]
    pub const fn yamy_was_raised(self) -> &'static str {
        self.pick(
            "yamy runs with the rights of an administrator, so it also works in windows of an administrator.\n\n\
             Shall keyrx do the same, now and when you sign in?\n\n\
             Yes: keyrx is copied to \"Program Files\" and starts with these rights.\n\
             No: in such windows the keys type as they are printed.\n\n\
             Windows asks for your permission in both cases, because yamy has to be ended.",
            "yamy は管理者として動いています(管理者の画面でも効きます)。\n\n\
             keyrx も同じように、管理者の画面でも使えるようにしますか?\n\n\
             はい: keyrx を Program Files に写し、次のサインインからも管理者として始めます。\n\
             いいえ: 管理者の画面では、刻印どおりの文字になります。\n\n\
             どちらでも、yamy を終わらせるために Windows が許可を1回たずねます。",
        )
    }

    #[must_use]
    pub const fn ask_raised(self) -> &'static str {
        self.pick(
            "keyrx is copied to \"Program Files\" and starts with the rights of an administrator when you \
             sign in. Then your keys also work in windows of an administrator.\n\n\
             Windows asks for your permission once. Go on?",
            "keyrx を Program Files に写し、サインイン時に管理者として始めます。\
             管理者の画面でも、同じキー配置を使えるようになります。\n\n\
             Windows が許可を1回たずねます。続けますか?",
        )
    }

    #[must_use]
    pub const fn yamy_stays(self) -> &'static str {
        self.pick(
            "yamy could not be ended. keyrx waits until it is gone.",
            "yamy を終わらせられませんでした。yamy が終わるまで keyrx は待ちます。",
        )
    }

    #[must_use]
    pub const fn failed(self) -> &'static str {
        self.pick("That did not work.", "できませんでした。")
    }

    #[must_use]
    pub const fn no_settings(self) -> &'static str {
        self.pick(
            "There is no settings file. Put one into this folder and choose \"Read the settings again\":",
            "設定ファイルがありません。このフォルダに置いて「設定を読み込み直す」を選んでください:",
        )
    }

    #[must_use]
    pub const fn settings_are_wrong(self) -> &'static str {
        self.pick(
            "Could not read the settings again.",
            "設定を読み込み直せませんでした。",
        )
    }

    #[must_use]
    pub const fn settings_are_read(self) -> &'static str {
        self.pick(
            "The new settings are in use.",
            "新しい設定に切り替えました。",
        )
    }

    #[must_use]
    pub const fn settings_changed(self) -> &'static str {
        self.pick(
            "The settings file was changed, but is not in use yet. \"Read the settings again\" uses it.",
            "設定ファイルが変わっていますが、まだ使っていません。「設定を読み込み直す」で使います。",
        )
    }

    #[must_use]
    pub const fn runs(self) -> &'static str {
        self.pick(
            "keyrx is on. Emergency: hold Esc alone for 5 seconds and the keys type as they are printed.",
            "keyrx が動いています。困った時は Esc だけを5秒押すと、普通のキーボードに戻ります。",
        )
    }

    /// What to say when the rules stop without the menu.
    #[must_use]
    pub fn turned_off(self, mode: Mode) -> Option<String> {
        match mode {
            Mode::Emergency => Some(
                self.resume_hint(self.pick("Stopped by the emergency keys.", "緊急停止しました。")),
            ),
            Mode::PassThrough => Some(self.stays_off()),
            _ => None,
        }
    }

    fn resume_hint(self, reason: &str) -> String {
        let action = self.entry(Entry::Resume);
        if self.japanese {
            format!(
                "{reason}普通のキーボードとして使えます。メニューの「{action}」で元に戻ります。"
            )
        } else {
            format!(
                "{reason} The keys type as printed. Choose \"{action}\" in the menu to restart."
            )
        }
    }

    #[must_use]
    pub fn stays_off(self) -> String {
        self.resume_hint(self.pick(
            "keyrx ended several times and stays off now.",
            "keyrx が何度も終了したため、停止しています。",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovery_notifications_name_the_actual_resume_action() {
        for japanese in [false, true] {
            let words = Words { japanese };
            for mode in [Mode::PassThrough, Mode::Emergency] {
                let text = words.turned_off(mode).unwrap_or_default();
                assert!(text.contains(words.entry(Entry::Resume)));
            }
        }
    }

    #[test]
    fn the_shared_menu_keeps_its_actions_in_order_in_both_languages() {
        for toggle in [Entry::Pause, Entry::Resume] {
            let actions = primary(Some(toggle));
            assert_eq!(actions.last(), Some(&toggle));
            #[cfg(feature = "viewer")]
            assert_eq!(actions.first(), Some(&Entry::ViewSettings));
            for japanese in [false, true] {
                let words = Words { japanese };
                for entry in &actions {
                    assert_ne!(words.entry(*entry), "KeyRx");
                }
            }
        }
        assert!(!primary(Some(Entry::EndYamy)).contains(&Entry::EndYamy));
    }
}
