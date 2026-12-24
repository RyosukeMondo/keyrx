// Key names and engine explanations, in words a person reads.
import { keyLabel, LAYOUTS, OUTPUTS } from '../shared/keys.js';
import { toToml } from '../shared/model.js';
import { ownerOf, ruleAt } from './store.js';

export const MODIFIERS = ['LCtrl', 'LShift', 'LAlt', 'LMeta', 'RCtrl', 'RShift', 'RAlt', 'RMeta'];

const SPECIAL = {
  Left: '←', Down: '↓', Up: '↑', Right: '→', Delete: 'Del', Backspace: 'BackSpace', Enter: 'Enter',
  MediaPlayPause: '再生/停止', Zenkaku: '半角/全角', Henkan: '変換', Muhenkan: '無変換', KatakanaHiragana: 'かな',
};

export const label = (name, layout) => SPECIAL[name] ?? keyLabel(name, layout);
export const combo = (names, layout) => names.map((n) => label(n, layout)).join(' + ');

export const layerTitle = (layer, layout) => `${label(ownerOf(layer), layout)} を押している間`;

export const switchOnly = (name, layout) => `${label(name, layout)} は押している間の切り替えだけで、文字は出ません`;

/** A sentence as parts: strings and { key: label }. */
export function sentenceParts(at, action, layout) {
  const k = (name) => ({ key: label(name, layout) });
  const out = (names) => ({ key: combo(names, layout) });
  if (!action) return [k(at.key), ' は刻印どおり'];
  if (at.layer) return [k(at.key), ' は ', out(action.keys)];
  if (action.keys) return [k(at.key), ' を押すと、', out(action.keys), ' になる'];
  const tap = action.tap ? k(action.tap) : '何もしない';
  const hold = action.holdLayer ? '別のキー配置' : k(action.hold);
  return [k(at.key), ' を軽く押すと ', tap, `、${action.after ?? 200}ミリ秒より長く押し続けると `, hold];
}

export const plain = (parts) => parts.map((p) => (typeof p === 'string' ? p : p.key)).join('');

/** One change, in words, with the layer it belongs to. */
export function changeText(config, at, layout) {
  const action = ruleAt(config, at);
  const prefix = at.layer ? `${layerTitle(at.layer, layout)}、` : '';
  return prefix + plain(sentenceParts(at, action, layout));
}

const KNOWN = new Set([...Object.values(LAYOUTS).flat(2).map(([name]) => name), ...OUTPUTS.flatMap(([, names]) => names), ...MODIFIERS]);

/** The engine's sentence without file line numbers and internal names. */
export function humanize(text, layout) {
  return text
    .replace(/ \[\d+行目\]/g, '')
    // A sentence of "while X is held" met without X held.
    .replace(/そのまま送りました。使わなかった規則: (\S+) → [^—]*— レイヤー hold_([A-Za-z0-9]+) がオフだったため。/g,
      (_, key, held) => `${key} の文は「${label(held, layout)} を押している間」だけのものなので、そのまま送りました。`)
    .replace(/使わなかった規則: (\S+) → [^—]*— レイヤー hold_([A-Za-z0-9]+) がオフだったため/g,
      (_, key, held) => `使わなかった文: ${key} の文は「${label(held, layout)} を押している間」だけのもの`)
    .replace(/レイヤー hold_([A-Za-z0-9]+)/g, (_, key) => `「${label(key, layout)} を押している間」の配置`)
    .replace(/ → /g, ' は ')
    .replace(/の配置 が/g, 'の配置が')
    .replace(/ ?[（(]「([^「」]+) を押している間」の配置がオン[）)]/g, '（$1 を押している間の文）')
    .replace(/\((「[^()]*)\)/g, '（$1）')
    .replace(/規則どおり/g, '文のとおり')
    .replace(/規則/g, '文')
    .replace(/[A-Za-z][A-Za-z0-9]*/g, (word) => (KNOWN.has(word) ? label(word, layout) : word));
}

/** Which rule each line of the configuration file is: line number -> address. */
export function ruleLines(config) {
  const lines = new Map();
  let layer = null;
  toToml(config).split('\n').forEach((line, index) => {
    const when = line.match(/^layer = "(.+)"$/);
    if (when) layer = when[1];
    const rule = line.match(/^([A-Za-z0-9]+) = /);
    if (rule && !['version', 'match', 'layer'].includes(rule[1])) lines.set(index + 1, { layer, key: rule[1] });
  });
  return lines;
}
