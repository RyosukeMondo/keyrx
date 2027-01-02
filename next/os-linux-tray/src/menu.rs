//! What the menu has. The order and the words are those of all systems
//! (`next/settings/menu.json`).

use keyrx_host::protocol::{DeviceState, Mode, Status};
use keyrx_os_windows_tray::picture::Look;
use keyrx_os_windows_tray::view::view;
use keyrx_os_windows_tray::words::{order, Entry, Words};

/// What the sign knows.
#[derive(Clone, Default)]
pub struct State {
    /// `None`: no service answers.
    pub status: Option<Status>,
    /// The administrator of this computer allowed keyrx to use a keyboard.
    pub allowed: bool,
    /// The names of the keyboards, to choose one of them.
    pub keyboards: Vec<String>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Action {
    /// Ask for the permission to use this keyboard.
    Allow(String),
    Problem,
    Layout,
    Pause,
    Resume,
    Start,
    Folder,
    Stop,
    Quit,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Line {
    /// Only to read.
    Text(String),
    Do(String, Action),
    More(String, Vec<Line>),
    Between,
}

/// The picture, and the first line of the menu.
#[must_use]
pub fn face(state: &State, words: Words) -> (Look, String) {
    if state.status.is_some() {
        let view = view(state.status.as_ref(), false, words);
        return (view.look, view.text);
    }
    let text = if state.allowed {
        words.pick("the service is stopped", "サービス停止中")
    } else {
        words.pick(
            "not allowed to use a keyboard yet",
            "キーボードを使う許可がまだありません",
        )
    };
    (Look::Off, format!("keyrx: {text}"))
}

fn has_problem(status: &Status) -> bool {
    let failed = |d: &keyrx_host::protocol::Device| d.state == DeviceState::Failed;
    status.keyboards.iter().any(failed) || status.mode == Mode::PassThrough
}

/// What is wrong, for a person.
#[must_use]
pub fn problems(status: &Status) -> String {
    let of_keyboards = status.keyboards.iter().filter_map(|d| {
        let problem = d.problem.as_ref()?;
        Some(format!("{}: {problem}", d.name))
    });
    let all: Vec<_> = of_keyboards.chain(status.notes.iter().cloned()).collect();
    all.join("\n")
}

fn help(state: &State, words: Words) -> Option<Line> {
    if let Some(status) = &state.status {
        let text = words.shared("problem").into();
        return has_problem(status).then_some(Line::Do(text, Action::Problem));
    }
    if state.allowed {
        return None;
    }
    let text = words.shared("permission").to_owned();
    Some(match state.keyboards.as_slice() {
        [] => Line::Text(
            words
                .pick("No keyboard found", "キーボードが見つかりません")
                .into(),
        ),
        [one] => Line::Do(text, Action::Allow(one.clone())),
        several => {
            let one = |name: &String| Line::Do(name.clone(), Action::Allow(name.clone()));
            Line::More(text, several.iter().map(one).collect())
        }
    })
}

fn details(status: &Status, words: Words) -> Line {
    let held = words.pick("keyboards used:", "使用中のキーボード");
    let version = format!(
        "KeyRx {} · {held} {}",
        status.version, status.keyboards_held
    );
    let mut lines = vec![Line::Text(version)];
    for board in &status.keyboards {
        let state = match board.state {
            DeviceState::NotChosen => continue,
            DeviceState::Held => words.pick("in use", "使用中"),
            _ => words.pick("not in use", "未取得"),
        };
        lines.push(Line::Text(format!("{} · {state}", board.name)));
    }
    lines.extend(status.profile.clone().map(Line::Text));
    let folder = words.pick("Open the folder of the layouts", "配列のフォルダを開く");
    lines.extend([Line::Between, Line::Do(folder.into(), Action::Folder)]);
    Line::More(words.shared("details").into(), lines)
}

/// The whole menu.
#[must_use]
pub fn lines(state: &State, words: Words) -> Vec<Line> {
    let (_, title) = face(state, words);
    let first = view(state.status.as_ref(), false, words).first;
    let status = state.status.as_ref();
    let mut all = vec![Line::Text(title)];
    for id in order() {
        let entry = |action| Line::Do(words.shared(id).into(), action);
        match id {
            "help" => all.extend(help(state, words)),
            "layout" if cfg!(feature = "viewer") => all.push(entry(Action::Layout)),
            "pause" if first == Some(Entry::Pause) => all.push(entry(Action::Pause)),
            "resume" if first == Some(Entry::Resume) => all.push(entry(Action::Resume)),
            "start" if status.is_none() && state.allowed => all.push(entry(Action::Start)),
            "details" => all.extend(status.map(|s| details(s, words))),
            "stop" if status.is_some() => all.extend([Line::Between, entry(Action::Stop)]),
            "quit" => all.extend([Line::Between, entry(Action::Quit)]),
            _ => {}
        }
    }
    all
}

#[cfg(test)]
#[path = "menu_tests.rs"]
mod tests;
