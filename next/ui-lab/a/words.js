// What keys, actions and engine sentences are called on screen.
import { keyLabel } from '../shared/keys.js';

const PROSE = { Space: 'Space', CapsLock: 'Caps', Left: '←', Right: '→', Up: '↑', Down: '↓', Backspace: 'BackSpace', Zenkaku: '半角/全角', Mute: '消音', MediaPlayPause: '再生/停止' };
const MODS = { LCtrl: 'Ctrl', LShift: 'Shift', LAlt: 'Alt', LMeta: 'Win' };

export const name = (key, layout) => PROSE[key] ?? keyLabel(key, layout);
export const combo = (keys, layout) => keys.map((k) => (keys.length > 1 && MODS[k]) || name(k, layout)).join(' + ');
export const whileHeld = (key, layout) => `${name(key, layout)} を押している間`;

export const heldSet = (key, layout) => `${whileHeld(key, layout)}の割り当て`;

/** What holding a tap-hold key does. */
export const holdName = (rule, key, layout) => (rule.holdLayer ? heldSet(key, layout) : MODS[rule.hold] ?? name(rule.hold, layout));

/** One rule in words, for lists. */
export function describe(rule, key, layout) {
  if (!rule) return '元に戻す';
  if (rule.keys) return `${combo(rule.keys, layout)} にする`;
  const tap = rule.tap ? name(rule.tap, layout) : '何もしない';
  return `軽く押すと ${tap}、押し続けると ${holdName(rule, key, layout)}（境目 ${rule.after ?? 200}ミリ秒）`;
}

/** An engine sentence with layer codes, key codes and line numbers made plain. */
export function plain(text, layers, layout) {
  const held = (id) => whileHeld(layers[id], layout);
  return text
    .replace(/ \[\d+行目\]/g, '')
    .replace(/使わなかった規則: (.+?) \(レイヤー (nav\d*) がオン\) — レイヤー \2 がオフだったため(。押した時に)?/g, (_, used, id, early) => {
      const first = name(layers[id], layout);
      const why = early ? `${first} が、まだ「押し続けた」と決まっていなかったため` : `${first} を押していなかったため`;
      return `${used} は使いませんでした（${why}）${early ?? ''}`;
    })
    .replace(/ ?\(レイヤー (nav\d*) がオン\)/g, (_, id) => `（${held(id)}）`)
    .replace(/レイヤー (nav\d*) がオンになった。/g, (_, id) => `「${held(id)}の割り当て」に切り替わった。`)
    .replace(/レイヤー (nav\d*) がオフになった。/g, 'ふだんの割り当てに戻った。')
    .replace(/レイヤー (nav\d*)/g, (_, id) => `${held(id)}の割り当て`)
    .replace(/規則/g, '設定')
    .replace(/[A-Z][A-Za-z0-9]+|(?<![A-Za-z])[A-Z](?![A-Za-z])/g, (word) => name(word, layout));
}
