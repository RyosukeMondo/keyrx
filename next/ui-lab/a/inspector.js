// The panel beside the keyboard: what the selected key should become.
import { OUTPUTS } from '../shared/keys.js';
import { describe, name, whileHeld, combo } from './words.js';
import { rulesOf, layerFor } from './store.js';
import { h } from './dom.js';

export const MODIFIERS = [['LCtrl', 'Ctrl'], ['LShift', 'Shift'], ['LAlt', 'Alt'], ['LMeta', 'Win']];
export const METER_MS = 500;

const chip = (key, ui, pressed, pick) => h('button', {
  type: 'button', class: 'chip', 'data-out': key, 'aria-pressed': String(pressed), onclick: (e) => pick(key, e.detail === 0),
}, name(key, ui.layout));

function picker(ui, current, pick) {
  const group = ([title, keys]) => [h('h4', {}, title), h('div', { class: 'chips' }, keys.map((k) => chip(k, ui, k === current, pick)))];
  const more = h('details', { open: ui.more, ontoggle: (e) => { ui.more = e.target.open; } },
    h('summary', {}, 'ほかのキー（文字・数字・F・日本語）'), OUTPUTS.slice(2).map(group));
  return [OUTPUTS.slice(0, 2).map(group), more];
}

function swapBody(ui, rule, act) {
  return [h('p', { class: 'how' }, '実物のキーを押すか、下から選びます。'), picker(ui, rule?.keys?.[0], act.output)];
}

function shortcutBody(ui, rule, act) {
  const mods = MODIFIERS.map(([key, label]) => h('button', {
    type: 'button', class: 'chip', 'data-mod': key, 'aria-pressed': String(ui.mods.has(key)), onclick: (e) => act.modifier(key, e.detail === 0),
  }, label));
  return [
    h('p', { class: 'how' }, '実物で Ctrl を押しながら C、のように押します。または下で順に選びます。'),
    h('h4', {}, '1. 一緒に押すキー'), h('div', { class: 'chips' }, mods),
    h('h4', {}, '2. 主なキー'), picker(ui, rule?.keys?.at(-1), act.output),
  ];
}

function holdChoices(ui, rule, act) {
  const layer = h('button', {
    type: 'button', class: 'wide', 'data-hold': 'layer', 'aria-pressed': String(Boolean(rule?.holdLayer)), onclick: (e) => act.holdLayer(e.detail === 0),
  }, h('b', {}, `${whileHeld(ui.selected, ui.layout)}だけ、別の配列`), h('span', {}, '例: 押しながら H で ←'));
  const mods = MODIFIERS.map(([key, label]) => h('button', {
    type: 'button', class: 'chip', 'data-hold': key, 'aria-pressed': String(rule?.hold === key), onclick: (e) => act.hold(key, e.detail === 0),
  }, label));
  return [h('h3', {}, '押し続けると'), layer, h('div', { class: 'chips' }, mods)];
}

function timing(ui, rule, act) {
  const after = rule?.after ?? ui.draft.after;
  const slider = h('input', {
    type: 'range', min: 80, max: METER_MS, step: 10, value: after, id: 'after',
    oninput: (e) => { act.preview(Number(e.target.value)); },
    onchange: (e) => act.after(Number(e.target.value)),
  });
  return [
    h('label', { for: 'after', class: 'h3' }, '軽く／押し続け の境目 ', h('output', { id: 'after-out' }, `${after}ミリ秒`)),
    slider,
    h('div', { class: 'meter', style: `--limit:${after / METER_MS}` }, h('i', { id: 'fill' }), h('em', {})),
    h('p', { class: 'how', id: 'held' }, '「ためす」で押すと、ここに押している時間が伸びます。'),
    h('div', { id: 'suggest' }),
  ];
}

function holdBody(ui, rule, act) {
  const tap = rule && !rule.keys ? rule.tap : ui.draft.tap ?? ui.selected;
  return [
    h('h3', {}, '軽く押すと'),
    h('p', { class: 'line' }, h('kbd', {}, name(tap, ui.layout)),
      h('button', { type: 'button', class: 'link', 'aria-expanded': String(ui.tapOpen), onclick: () => act.openTap() }, '変える')),
    ui.tapOpen ? picker(ui, tap, act.output) : null,
    holdChoices(ui, rule, act),
    timing(ui, rule, act),
  ];
}

const BODIES = { swap: swapBody, hold: holdBody, shortcut: shortcutBody };
const TABS = [['swap', '別のキーにする'], ['hold', '軽く押すと・押し続けると で分ける'], ['shortcut', 'ショートカット（Ctrl+C など）']];

function intro(ui) {
  const step = (text) => h('li', {}, text);
  return [
    h('h2', {}, ui.view === 'base' ? 'キーを1つ選ぶ' : `${whileHeld(ui.owner, ui.layout)}の配列`),
    h('p', {}, ui.view === 'base' ? '実物のキーを押すか、左の絵をクリックします。' : `${name(ui.owner, ui.layout)} を押している間だけ変わるキーを決めます。変えたいキーを押すか、クリックします。決めていないキーは、ふだんと同じです。`),
    h('ol', { class: 'steps' }, step('変えたいキーを選ぶ'), step('何にするかを決める'), step('下の「ためす」で打ってみる')),
  ];
}

export function drawInspector(root, ui, config, act) {
  if (!ui.selected) return root.replaceChildren(...intro(ui).flat());
  const rule = rulesOf(config, ui.view)[ui.selected];
  const focus = root.contains(document.activeElement) ? document.activeElement.outerHTML : null;
  const tabs = TABS.filter(([id]) => id !== 'hold' || ui.view === 'base').map(([id, text]) => h('button', {
    type: 'button', 'data-tab': id, 'aria-pressed': String(ui.tab === id), onclick: (e) => act.tab(id, e.detail === 0),
  }, text));
  const revert = h('button', { type: 'button', 'data-tab': 'revert', disabled: !rule, onclick: (e) => act.revert(e.detail === 0) }, '元に戻す');
  const where = ui.view === 'base' ? null : h('p', { class: 'now' }, `${whileHeld(ui.owner, ui.layout)}の配列`);
  root.replaceChildren(
    where ?? '',
    h('h2', {}, h('kbd', {}, name(ui.selected, ui.layout)), ' を'),
    h('p', { class: 'now' }, rule ? `いま: ${rule.keys ? `${combo(rule.keys, ui.layout)} になる` : describe(rule, ui.selected, ui.layout)}` : 'いま: そのまま'),
    h('div', { class: 'tabs', role: 'group', 'aria-label': 'どうする' }, tabs, revert),
    h('div', { class: 'body' }, BODIES[ui.tab](ui, rule, act).flat(3).filter(Boolean)),
    h('button', { type: 'button', class: 'link', onclick: (e) => act.other(e.detail === 0) }, '別のキーを選ぶ'),
  );
  if (focus) [...root.querySelectorAll('button, input, summary')].find((n) => n.outerHTML === focus)?.focus();
}

export { layerFor };
