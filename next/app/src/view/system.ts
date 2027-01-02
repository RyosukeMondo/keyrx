// What the page says in another way on each system, and nothing else: how the
// keys are called there, and how to get back to the page.
import { onLinux, onMac } from '../model/keys.ts';
import menu from '../../../settings/menu.json';

interface System {
  /** What is printed on a modifier, where `held` names it. */
  label: Record<string, string>;
  /** Shift, Ctrl, Alt and the key of the system, to choose them. */
  modifiers: [string, string, string, string];
  legend: string;
  /** The names of keys that differ from the usual ones: alone, and in chords. */
  keys?: Record<string, string>;
  short?: Record<string, string>;
  /** About a rule for a key that arrives as another one. */
  zenkaku?: string;
  /** The page is no longer answered. */
  expired: string;
  lost: string;
  refused: string;
  unprepared: string;
  silent: string;
  start: string;
}

const tray = {
  expired: 'トレイの「K」から開き直してください。',
  lost: `設定画面とトレイの接続が切れました。K から「${menu.layout.ja}」を開き直してください。`,
  refused: 'トレイの「K」から開き直してください。',
  unprepared: 'トレイから開き直してください。',
  silent: 'トレイから応答がありません。',
};

export const windows: System = {
  ...tray,
  label: { Meta: 'Win' },
  modifiers: ['⇧ Shift', '⌃ Ctrl', 'Alt', '⊞ Win'],
  legend: '⌃ は Ctrl、⇧ は Shift、⊞ は Win を表します。',
  zenkaku: 'Windows の半角／全角は Grave として届きます。入力に Zenkaku を指定した行は使えません。入力側を Grave に変更してください。',
  start: '「K」が見当たらない場合は、スタートメニューから keyrx を起動してください。',
};

const apple: System = {
  ...tray,
  label: { Meta: '⌘', Alt: '⌥', Ctrl: '⌃' },
  modifiers: ['⇧ Shift', '⌃ Control', '⌥ Option', '⌘ Command'],
  legend: '⌃ は Control、⇧ は Shift、⌥ は Option、⌘ は Command を表します。',
  start: `メニューバーの K で「${menu.start.ja}」を選んでください。`,
};

// A desktop may have no place for the "K": the list of programs is always there.
const again = 'K のメニュー、またはアプリの一覧の「KeyRx」から開き直してください。';
const linux: System = {
  label: { Meta: 'Super' },
  modifiers: ['⇧ Shift', '⌃ Ctrl', 'Alt', '⊞ Super'],
  legend: '⌃ は Ctrl、⇧ は Shift、⊞ は Super（Windows キー）を表します。',
  keys: { LMeta: '左Super', RMeta: '右Super' },
  short: { LMeta: 'Super' },
  zenkaku: 'ほとんどのキーボードの半角／全角は Grave として届きます。入力に Zenkaku を指定した行は働かないことがあります。入力側を Grave に変更してください。',
  expired: again,
  lost: '設定画面と KeyRx の接続が切れました。' + again,
  refused: again,
  unprepared: again,
  silent: 'KeyRx から応答がありません。',
  start: `「K」が見当たらない場合は、アプリの一覧から KeyRx を開いてください。変換が止まっている時は「${menu.start.ja}」を選んでください。`,
};

const here = typeof navigator !== 'undefined';
export const mac = here && onMac();
export const system = mac ? apple : here && onLinux() ? linux : windows;
