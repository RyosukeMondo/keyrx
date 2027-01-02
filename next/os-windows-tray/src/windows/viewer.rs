//! Open the local viewer only on a menu click. The page has ordinary rights.
use keyrx_os_windows::windows::look::is_raised;

use super::{no_folders, service, start, Words};
use crate::http;
use crate::viewer::{Cancellation, Consent, Viewer};
use std::cell::RefCell;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EndDialog, EnumThreadWindows, GetClassNameW, KillTimer, SetTimer, IDNO, IDYES, MB_DEFBUTTON2,
    MB_ICONQUESTION, MB_YESNO,
};

thread_local! {
    static QUESTION: RefCell<Option<Cancellation>> = const { RefCell::new(None) };
}

// Both callbacks run in the message loop of this one question. Even a box
// behind the browser is dismissed when the page cancels or the wait expires.
unsafe extern "system" fn close_question(window: HWND, _: LPARAM) -> BOOL {
    let mut class = [0; 16];
    // SAFETY: the buffer has room for 16 UTF-16 units. This thread owns
    // just one dialog. No other process or thread gets a message.
    unsafe {
        if GetClassNameW(window, class.as_mut_ptr(), 16) == 6
            && class[..6].iter().copied().eq("#32770".encode_utf16())
        {
            EndDialog(window, IDNO as isize);
            return 0;
        }
    }
    1
}

unsafe extern "system" fn tick(_: HWND, _: u32, _: usize, _: u32) {
    if QUESTION.with(|q| q.borrow().as_ref().is_some_and(Cancellation::expired)) {
        // SAFETY: enumerate only windows belonging to this dedicated thread.
        unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(close_question), 0) };
    }
}

fn allow(words: Words, consent: Consent, stop: Cancellation) -> bool {
    let message = match consent {
        Consent::Save => words.pick(
            "Back up, save and apply the reviewed changes now?",
            "確認した配列をバックアップして保存し、すぐに反映しますか？",
        ),
        Consent::Reload => words.pick(
            "Read the current settings again and use them with administrator rights?",
            "設定ファイルを読み込み直して、管理者の権限で使いますか？",
        ),
        Consent::Try => words.pick(
            "Allow this page to pause remapping for up to one minute? Choose Start in the browser within 20 seconds of allowing.",
            "キーの入れ替えを最長1分間休みますか？許可したら20秒以内にブラウザーで「確認を始める」を押してください。",
        ),
    };
    if stop.expired() {
        return false;
    }
    // SAFETY: a thread timer for this dialog's message loop, removed on
    // return. Refuse the request if the safety timer cannot be started.
    let timer = unsafe { SetTimer(null_mut(), 0, 200, Some(tick)) };
    if timer == 0 {
        return false;
    }
    QUESTION.set(Some(stop.clone()));
    let answer = start::message(words, message, MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2);
    // SAFETY: the timer belongs to this thread.
    unsafe { KillTimer(null_mut(), timer) };
    QUESTION.set(None);
    !stop.expired() && answer == IDYES
}

pub(super) fn open(words: Words) {
    let Ok(folder) = no_folders().profiles() else {
        return start::say(words, words.failed());
    };
    let consent = is_raised().then_some(move |what, stop| allow(words, what, stop));
    let mut page = Viewer::new(folder, service::connect, consent);
    if is_raised() && start::message(
        words,
        words.pick(
            "For 10 minutes, allow this settings window to save and apply edits to the active layout with administrator rights? Choose No to confirm each save.",
            "この設定画面で10分間、使用中の配列の保存と反映を管理者権限で許可しますか？「いいえ」なら保存のたびに確認します。",
        ),
        MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
    ) == IDYES {
        page.allow_edits();
    }
    if http::serve(
        start::browser,
        crate::viewer::ASSETS,
        move |path, attempt, revision, data| page.handle(path, attempt, revision, data),
    )
    .is_err()
    {
        start::say(
            words,
            words.pick(
                "The settings page could not open. Check your default browser.",
                "設定画面を開けませんでした。既定のブラウザーを確認してください。",
            ),
        );
    }
}
