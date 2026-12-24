// The screen state, who is listening to the real keyboard, and drawing.
import { startTyping } from '../shared/lab.js';
import { keyFromCode } from '../shared/keys.js';
import { toToml } from '../shared/model.js';
import { createStore, layerFor, layerKeys, rulesOf } from './store.js';
import { drawBoard, drawViews } from './board.js';
import { drawInspector, METER_MS } from './inspector.js';
import { drawRows, tryQuestion } from './tryout.js';
import { createLog } from './log.js';
import { createAdvisor } from './advice.js';
import { describe, name, heldSet, plain } from './words.js';
import { listen, listening } from './listen.js';
import { drawBar } from './bar.js';
import { h } from './dom.js';

const $ = (id) => document.getElementById(id);
const ui = { layout: 'jis', view: 'base', selected: null, tab: 'swap', lit: null, open: null, more: false, tapOpen: false, listOpen: false, note: '', down: new Set(), mods: new Set(), draft: { after: 200 } };
let cards = [];
let typing = null;
const log = createLog();
// The configuration the engine is running: it lags `store.config` while keys
// still held are released under the old one.
let running = null;
const store = createStore((config) => {
  if (ui.view !== 'base' && !layerKeys(config)[ui.view]) Object.assign(ui, { view: 'base', selected: null });
  typing.releaseAll();
  running = config;
  typing.use(config);
  draw();
});
const advisor = createAdvisor((key, after) => {
  const next = structuredClone(store.config);
  next.base[key].after = after;
  return typing.compare(next);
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
    const layer = layerFor(store.owners, ui.selected);
    const held = ui.selected;
    store.set('base', held, { tap: tapNow(), holdLayer: layer, after: afterNow() });
    Object.assign(ui, { view: layer, selected: null, note: `${heldSet(held, ui.layout)}を作りました。変えるキーを選んでください` });
    draw();
    listenHere(byKeyboard);
  },
  preview(after) {
    $('after-num').value = after;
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
  const idle = $('ear-mode').textContent === 'きめる' ? 'ここをクリックすると、実物のキーで決められます' : 'ここをクリックすると、実物のキーで選べます';
  $('ear-ask').textContent = on ? asks : idle;
  $('ear-hint').textContent = on ? 'この欄で受付中。やめる: ほかをクリックか Esc 長押し' : off('ear');
  $('try-ask').textContent = trying ? tryQuestion(ui, store.owners) : 'ここをクリックして打つと、何が届くか分かります';
  $('try-hint').textContent = trying ? 'この欄で受付中（Tab も）。やめる: ほかをクリックか Esc 長押し' : off('trypad');
}

function drawSuggestion() {
  const slot = $('suggest');
  const current = rule();
  if (!slot || !current || current.keys) return;
  const offer = advisor.offer(cards, ui.selected, current.after ?? 200, ui.layout);
  if (!offer) return slot.replaceChildren();
  const accept = () => { advisor.accept(offer); act.after(offer.to); };
  slot.replaceChildren(h('p', {}, offer.text),
    offer.blocked ? '' : h('button', { type: 'button', class: 'wide', onclick: accept }, h('b', {}, `境目を ${offer.to}ミリ秒にする`)));
  slot.scrollIntoView({ block: 'nearest' });
}

function toggleRow(id, entry) {
  ui.open = ui.open === id ? null : id;
  ui.lit = ui.open === null ? null : entry.card.key;
  if (ui.open !== null) {
    // Show the arrangement the rule that was used belongs to.
    const used = entry.card.steps.map((s) => /使った規則: .*レイヤー (nav\d*) がオン/.exec(s.text)).find(Boolean);
    ui.view = used && layerKeys(store.config)[used[1]] ? used[1] : 'base';
    ui.selected = null;
  }
  draw();
}

function drawTry() {
  const entries = log.entries(cards);
  drawRows($('rows'), entries, { layout: ui.layout, config: store.config, open: ui.open, onToggle: toggleRow });
  const last = entries.at(-1);
  const said = last && last.card.kind !== 'undecided' ? plain(last.card.because, last.owners, ui.layout) : '';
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
  running = store.config;
  typing = await startTyping({
    config: running,
    layout: ui.layout,
    onChange(next) {
      cards = next.cards;
      log.see(cards, running, store.owners);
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
    log.clear();
    advisor.clear();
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
