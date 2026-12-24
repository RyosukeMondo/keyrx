// The drawn keyboard: legends say what each key does now.
import { LAYOUTS, keyLabel } from '../shared/keys.js';
import { combo, holdName, heldSet, name, describe } from './words.js';
import { rulesOf, layerKeys } from './store.js';
import { h } from './dom.js';

const SHORT = { LCtrl: 'Ctrl', LShift: 'Shift', LAlt: 'Alt', LMeta: 'Win' };

function legends(key, label, rule, layout) {
  if (!rule) return [h('span', { class: 'leg' }, label)];
  const short = (k) => (k === 'Space' ? 'Space' : keyLabel(k, layout));
  const tap = rule.keys ? (rule.keys.length > 1 ? combo(rule.keys, layout) : short(rule.keys[0])) : rule.tap ? short(rule.tap) : '—';
  const parts = [tap === label ? null : h('span', { class: 'was' }, `元 ${label}`), h('span', { class: `leg new${tap.length > 5 ? ' long' : ''}` }, tap)];
  if (!rule.keys) parts.push(h('span', { class: 'front' }, rule.holdLayer ? '割り当て' : SHORT[rule.hold] ?? name(rule.hold, layout)));
  return parts;
}

/** Draws the keyboard into `root`; `state` is the screen state. */
export function drawBoard(root, state, config, onPick) {
  const { layout, view, selected, lit, down } = state;
  const rules = rulesOf(config, view);
  const owner = view === 'base' ? null : layerKeys(config)[view];
  const focused = document.activeElement?.dataset?.key;
  root.replaceChildren(...LAYOUTS[layout].map((row) => h('div', { class: 'row' }, row.map(([key, printed, width]) => {
    // The sentences say Space, so the cap does too.
    const label = key === 'Space' ? 'Space' : printed;
    if (!key) return h('span', { class: 'gap', style: `--w:${width}` });
    const rule = rules[key];
    const classes = ['cap', rule && 'changed', key === selected && 'selected', key === lit && 'lit', down.has(key) && 'down', key === owner && 'owner', view !== 'base' && !rule && key !== owner && 'same'];
    // A key without a rule here keeps its usual one, so the picture shows that.
    const usual = view === 'base' ? null : config.base[key];
    const says = rule ? `${name(key, layout)}: ${describe(rule, key, layout)}` : usual ? `${name(key, layout)}: ふだんと同じ、${describe(usual, key, layout)}` : name(key, layout);
    return h('button', {
      type: 'button', class: classes.filter(Boolean).join(' '), style: `--w:${width}`, 'data-key': key,
      'aria-label': key === owner ? `${says}（このキーを押している間の割り当てを表示中）` : says, 'aria-pressed': String(key === selected),
      title: rule && !rule.keys ? `押し続けると ${holdName(rule, key, layout)}` : null,
      onclick: (event) => onPick(key, event.detail === 0),
    }, key === owner ? [h('span', { class: 'leg' }, label), h('span', { class: 'front' }, 'この間だけ')] : legends(key, label, rule ?? usual, layout));
  }))));
  if (focused) root.querySelector(`[data-key="${focused}"]`)?.focus();
}

/** The switch between the usual arrangement and each held one. */
export function drawViews(root, state, config, onView) {
  const tabs = [['base', 'ふだんの割り当て'], ...Object.entries(layerKeys(config)).map(([id, key]) => [id, heldSet(key, state.layout)])];
  root.replaceChildren(...tabs.map(([id, text]) => h('button', {
    type: 'button', 'aria-pressed': String(state.view === id), 'data-view': id, onclick: () => onView(id),
  }, text)));
}
