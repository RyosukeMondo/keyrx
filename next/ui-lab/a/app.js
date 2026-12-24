// The screen state, who is listening to the real keyboard, and drawing.
import { startTyping } from '../shared/lab.js';
import { keyFromCode } from '../shared/keys.js';
import { toToml } from '../shared/model.js';
import { createStore, layerFor, layerKeys, rulesOf } from './store.js';
import { drawBoard, drawViews } from './board.js';
import { drawInspector, METER_MS } from './inspector.js';
import { drawRows, suggestion, tryQuestion } from './tryout.js';
import { describe, name, whileHeld, plain } from './words.js';
import { listen, listening } from './listen.js';
import { drawBar } from './bar.js';
import { h } from './dom.js';

const $ = (id) => document.getElementById(id);
const ui = { layout: 'jis', view: 'base', selected: null, tab: 'swap', lit: null, open: null, more: false, tapOpen: false, listOpen: false, note: '', down: new Set(), mods: new Set(), draft: { after: 200 } };
let cards = [];
let typing = null;
const store = createStore((config) => {
  if (ui.view !== 'base' && !layerKeys(config)[ui.view]) Object.assign(ui, { view: 'base', selected: null });
  typing.use(config);
  draw();
});

const listenHere = (byKeyboard, id = 'ear') => { if (!byKeyboard) $(id).focus(); };
const rule = () => rulesOf(store.config, ui.view)[ui.selected];

function select(key, byKeyboard) {
  const found = rulesOf(store.config, ui.view)[key];
  const tab = !found ? 'swap' : !found.keys ? 'hold' : found.keys.length > 1 ? 'shortcut' : 'swap';
  Object.assign(ui, { selected: key, tab, lit: null, tapOpen: false, mods: new Set(), draft: { after: 200 }, note: '', done: false });
  draw();
  if (byKeyboard) $('inspector').querySelector('button')?.focus();
  else $('ear').focus();
}

/** A choice is complete: show it and let the user type at once. */
function assign(next, byKeyboard) {
  ui.note = `${name(ui.selected, ui.layout)}: ${describe(next, ui.selected, ui.layout)} — 下で試せます`;
  ui.done = true;
  store.set(ui.view, ui.selected, next);
  draw();
  listenHere(byKeyboard, 'trypad');
}

const act = {
  output(key, byKeyboard) {
    if (ui.tab === 'hold') {
      ui.tapOpen = false;
      ui.draft.tap = key;
      if (rule() && !rule().keys) return assign({ ...rule(), tap: key }, byKeyboard);
      draw();
      return listenHere(byKeyboard);
    }
    const mods = ui.tab === 'shortcut' ? [...ui.mods].filter((m) => m !== key) : [];
    return assign({ keys: [...mods, key] }, byKeyboard);
  },
  modifier(key, byKeyboard) {
    if (!ui.mods.delete(key)) ui.mods.add(key);
    draw();
    listenHere(byKeyboard);
  },
  tab(id, byKeyboard) {
    Object.assign(ui, { tab: id, tapOpen: false });
    draw();
    listenHere(byKeyboard);
  },
  openTap() { ui.tapOpen = !ui.tapOpen; draw(); },
  hold(key, byKeyboard) { assign({ tap: tapNow(), hold: key, after: afterNow() }, byKeyboard); },
  holdLayer(byKeyboard) {
    const layer = layerFor(store.config, ui.selected);
    const held = ui.selected;
    store.set('base', held, { tap: tapNow(), holdLayer: layer, after: afterNow() });
    Object.assign(ui, { view: layer, selected: null, note: `${whileHeld(held, ui.layout)}の配列を作りました。変えるキーを選んでください` });
    draw();
    listenHere(byKeyboard);
  },
  preview(after) {
    $('after-out').textContent = `${after}ミリ秒`;
    document.querySelector('.meter').style.setProperty('--limit', after / METER_MS);
  },
  after(after) {
    ui.draft.after = after;
    if (rule() && !rule().keys) store.set(ui.view, ui.selected, { ...rule(), after });
  },
  revert(byKeyboard) {
    store.set(ui.view, ui.selected, undefined);
    draw();
    listenHere(byKeyboard);
  },
  other(byKeyboard) {
    ui.selected = null;
    draw();
    listenHere(byKeyboard);
  },
};
const tapNow = () => (rule() && !rule().keys ? rule().tap : ui.draft.tap ?? ui.selected);
const afterNow = () => rule()?.after ?? ui.draft.after;

function drawEar() {
  const on = listening($('ear'));
  const trying = listening($('trypad'));
  const off = (id) => (document.activeElement === $(id) ? 'Enter で受付開始（Tab は次へ進みます）' : '休み中');
  const key = ui.selected && name(ui.selected, ui.layout);
  const asks = !ui.selected ? '変えたいキーを押してください' : ui.tab === 'hold' ? `${key} を軽く押した時に出すキーを押してください` : `${key} の代わりに出すキーを押してください`;
  $('ear-mode').textContent = ui.selected && (on || !ui.done) ? 'きめる' : 'えらぶ';
  $('ear-ask').textContent = on ? asks : 'ここをクリックすると、実物のキーで選べます';
  $('ear-hint').textContent = on ? '受付中。やめるには、ほかの場所をクリックか Esc 長押し' : off('ear');
  $('try-ask').textContent = trying ? tryQuestion(ui, layerKeys(store.config)) : 'ここをクリックして打つと、何が届くか分かります';
  $('try-hint').textContent = trying ? '受付中（Tab も届きます）。やめるには、ほかの場所をクリックか Esc 長押し' : off('trypad');
}

function drawSuggestion() {
  const slot = $('suggest');
  const current = rule();
  if (!slot || !current || current.keys) return;
  const after = current.after ?? 200;
  const found = suggestion(cards, ui.selected, after);
  slot.replaceChildren(...(found ? [
    h('p', {}, `さっき ${found.held}ミリ秒で離した入力は、境目を少し超えて「押し続け」になりました。軽く押したつもりなら:`),
    h('button', { type: 'button', class: 'wide', onclick: () => act.after(found.to) }, h('b', {}, `境目を ${found.to}ミリ秒にする`)),
  ] : []));
}

function drawTry() {
  const layers = store.config.owners;
  drawRows($('rows'), cards, {
    layout: ui.layout, config: store.config, layers, open: ui.open,
    onToggle(id, card) {
      ui.open = ui.open === id ? null : id;
      ui.lit = ui.open === null ? null : card.key;
      // Show the arrangement the rule that was used belongs to.
      const used = card.steps.map((s) => /使った規則: .*レイヤー (nav\d*) がオン/.exec(s.text)).find(Boolean);
      if (ui.open !== null) ui.view = used && layerKeys(store.config)[used[1]] ? used[1] : 'base';
      if (ui.open !== null && ui.selected) ui.selected = null;
      draw();
    },
  });
  const last = cards.at(-1);
  const said = last && last.kind !== 'undecided' ? plain(last.because, layers, ui.layout) : '';
  if ($('say').textContent !== said) $('say').textContent = said;
}

function draw() {
  ui.owner = layerKeys(store.config)[ui.view];
  drawViews($('views'), ui, store.config, (view) => { Object.assign(ui, { view, selected: null, lit: null }); draw(); });
  drawBoard($('board'), ui, store.config, select);
  drawInspector($('inspector'), ui, store.config, act);
  drawBar(ui, store, draw);
  drawTry();
  drawSuggestion();
  drawEar();
  for (const b of document.querySelectorAll('[data-layout]')) b.setAttribute('aria-pressed', String(b.dataset.layout === ui.layout));
}

/** A real key while the "choose" box listens. */
function chosen(code, held) {
  const key = keyFromCode(code, ui.layout);
  if (!key) return;
  if (!ui.selected) return select(key, false);
  const isModifier = /^[LR](Ctrl|Shift|Alt|Meta)$/.test(key);
  if (ui.tab === 'shortcut') {
    if (isModifier) return;
    ui.mods = new Set([...ui.mods, ...held]);
  }
  act.output(key, false);
}

async function start() {
  typing = await startTyping({
    config: store.config,
    layout: ui.layout,
    onChange(next) {
      cards = next.cards;
      ui.down = new Set(next.down);
      drawBoard($('board'), ui, store.config, select);
      drawTry();
      drawSuggestion();
    },
  });
  $('ear').addEventListener('mousedown', () => {
    if (!ui.done) return;
    Object.assign(ui, { selected: null, done: false });
    draw();
  });
  listen({ ui, typing, chosen, redraw: drawEar });
  // ../explain/ reads this session from window.opener.
  window.keyrxSession = () => ({ config: toToml(store.config), recording: typing.recording(false) });
  window.addEventListener('beforeunload', (event) => {
    if (store.changes().length) event.preventDefault();
  });
  for (const b of document.querySelectorAll('[data-layout]')) {
    b.addEventListener('click', () => {
      Object.assign(ui, { layout: b.dataset.layout, selected: null });
      typing.layout = ui.layout;
      draw();
    });
  }
  $('forget').addEventListener('click', () => {
    Object.assign(ui, { open: null, lit: null, note: '入力の記録を消しました' });
    typing.forget();
    draw();
  });
  draw();
  $('ear').focus();
  document.body.dataset.ready = 'yes';
}

start().catch((error) => {
  $('ear-ask').textContent = `読み込めませんでした: ${error.message ?? error}`;
  throw error;
});
