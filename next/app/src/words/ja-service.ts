// The sentences of the service in Japanese, by their kind. A kind that is not
// here, from a newer service or in the words of the system, is quoted as it is.
import type { Known, Reason } from '../backend/reason.ts';

type Facts<K, T = Known> = T extends { kind: infer Kind } ? (K extends Kind ? T : never) : never;
type Say = { [K in Known['kind']]: (facts: Facts<K>) => string };

/** `next/os-windows` says some things that have no kind yet. */
type Else = (text: string) => string | null;

const nested = (reason: Reason, elsewhere: Else) => serviceInJapanese(reason, elsewhere) ?? ('detail' in reason ? `「${reason.detail}」` : '理由は分かりません。');

const say = (elsewhere: Else): Say => ({
  another_keyrx: () => 'もうひとつの keyrx が使っています。そちらを止めてから、端末で「keyrx resume」と打ってください。',
  held_by_another: () => 'ほかのプログラムが、このキーボードを独り占めしています。',
  gone: () => 'もう、つながっていません。',
  no_right: ({ path }) => `${path} を読む権限がありません。グループの追加と udev のルールが要ります（next/os-linux/system/README.md）。`,
  cannot_read: ({ path, detail }) => `${path} を読めません（${detail}）。`,
  cannot_lock: ({ detail }) => `ほかの keyrx と同時に使わないための印を、付けられません（${detail}）。`,

  emergency_keys: () => '非常キーが押されたので、どのキーボードも使っていません。再開すると、また使います。',
  keys_lost: () => 'keyrx がしばらく動けず、その間に、パソコンが覚えておける数より多くのキーが打たれました（1つを押したままでも、そうなります）。非常キーも打たれたかもしれないので、どのキーボードも使っていません。再開すると、また使います。',
  crashed: ({ times }) => `続けて ${times}回、異常終了したので、どのキーボードにも触れていません。再開すると、もう一度使ってみます。`,
  crashes_not_counted: ({ detail }) => `異常終了の回数を数えられないので、どのキーボードにも触れていません（${detail}）。再開すると、それでも使います。`,
  stands_by: ({ programs }) => `${programs.join('、')} もキーを変えるので、keyrx は待っています。`,
  beside: ({ programs }) => `${programs.join('、')} もキーを変えるので、働かないルールがあるかもしれません。`,
  kept_unreadable: ({ detail }) => `使い続けることにした設定の控えを、読めません（${detail}）。`,
  kept_damaged: () => '使い続けることにした設定の控えが、壊れています。もう一度、設定を選んで反映してください。',
  kept_changed: ({ profile }) => `設定「${profile}」のファイルは、使い続けることにした時から変わっています。keyrx は、その時の内容で始めました。`,
  kept_unusable: ({ profile, because }) => `設定「${profile}」のファイルは、いま使えません。keyrx は、使い続けることにした時の内容で始めました。理由: ${nested(because, elsewhere)}`,
  rules_off: ({ match, rules, because }) => `「${match}」だけのルール ${rules}個は、いま働きません: ${nested(because, elsewhere)}`,
  program_unknown: ({ rules, because }) => `前面のアプリが分からないので、アプリを指定したルール ${rules}個は、いま働きません: ${nested(because, elsewhere)}`,

  apps_not_running: () => '前面のアプリを見分けるプログラム（keyrx apps）が、いまの画面で動いていません。',
  apps_ended: () => '前面のアプリを見分けるプログラム（keyrx apps）が、終わりました。',
  apps_silent: () => '前面のアプリを見分けるプログラム（keyrx apps）が、答えません。',
  not_asked_yet: () => 'まだ調べていません。',
  gnome_wayland: () => 'GNOME（Wayland）は、拡張機能なしではどのプログラムにも教えません。X11 のセッションなら見分けられます。',
  kde_desktop_file: () => 'KDE は、/usr/share/applications に keyrx-apps.desktop があるプログラムにだけ教えます。または、この版の KDE は、もう教えません。',
  kde_switched_off: () => 'KDE には聞かないように、keyrx apps が設定されています（--without-kde か KEYRX_WITHOUT_KDE）。',
  desktop_tells_nobody: () => 'このデスクトップは、プログラムに教えません。',
  desktop_silent: () => 'デスクトップが答えません。',
  no_window_manager: () => '教えてくれるウィンドウマネージャーが動いていません（EWMH）。',
  window_manager_silent: () => 'ウィンドウマネージャーが教えません（_NET_ACTIVE_WINDOW）。',

  program_without_name: () => '前面のウィンドウのプログラムが、名前を教えません。',

  service_ends: () => 'keyrx 本体は、いま終わるところです。',
  keys_do_not_answer: () => 'keyrx 本体の、キーを受け持つ部分が答えません。',
  keys_stay_down: ({ keys }) => `ほかのプログラムには、${keys.join('、')} が押されたままになっています。keyrx には、それを直すためにキーボードへ書き込む権限がありません。keyrx を一時停止して、そのキーを一度押して離してから、再開してください。`,
  apps_taken: ({ program }) => `前面のアプリは、もう別のプログラム（${program}）が知らせています。`,
  ask_again_later: ({ seconds }) => `前の確かめで、2つのキーが押されませんでした。${seconds}秒待ってから、もう一度押してください。`,
  record_taken: () => 'もう別のプログラムが記録しています。',
  record_asked: () => '別のプログラムが、記録を確かめるキーを待っています。',
  no_keyboard: () => 'keyrx がいま使っているキーボードが無いので、記録できません。',
  session_away: () => '画面がロックされている間や、別の人が使っている間は、記録できません。',
  session_unknown: () => '画面がロックされたかを調べる仕組み（logind）が無いので、記録できません。keyrx 本体を「keyrx run --record-without-logind」で始めると、記録できます。',
  records_nothing: () => 'この画面は、いま記録していません。',
  no_rules: () => 'いま働いているルールがありません。',
  rules_unknown: () => 'そのルールは、いまは動いていず、記録の中にもありません。',
  no_trial: () => '試しているルールがありません。',
  no_such_profile: ({ profile, folder }) => `設定「${profile}」が、${folder} にありません。`,
  profile_has_problems: ({ profile }) => `設定「${profile}」には直す所があるので、使えません。`,
  profile_slow: ({ profile, limit_ms }) => `設定「${profile}」は、${limit_ms / 1000}秒たっても読み終わりませんでした。`,
  profile_reading: () => 'まだ、別の設定を読んでいるところです。少し待って、もう一度押してください。',
  too_many_programs: ({ most }) => `つながっているプログラムが多すぎます（${most}まで）。使っていない keyrx の画面やコマンドを閉じてください。`,
  cannot_keep: ({ detail }) => `このルールを、次に始まる時のために書き残せません（${detail}）。`,
});

/** `null`: there are no words for it here. */
export function serviceInJapanese(reason: Reason, elsewhere: Else): string | null {
  if (reason.kind === 'other') return elsewhere(reason.detail);
  const words: Record<string, ((facts: never) => string) | undefined> = say(elsewhere);
  const found = Object.hasOwn(words, reason.kind) ? words[reason.kind] : undefined;
  return found ? found(reason as never) : null;
}
