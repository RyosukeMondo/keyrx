// Trying keys: what arrived, why, the log, and help with a tap-hold misfire.
import { el, button } from './dom.js';
import { listener } from './capture.js';
import { showOffer } from './offer.js';
import { logRow } from './log.js';
import { label, humanize, ruleLines, switchOnly, MODIFIERS } from './words.js';

const $ = (id) => document.getElementById(id);

export function createTrial(app) {
  const t = {
    app, typing: null, config: app.store.config, lines: new Map(), cards: [],
    frozen: [], // cards judged by earlier configurations
    got: [], // [[names]] the computer received in the latest try
    down: [], // physical keys that are down
    retry: null, // what to say after advice was applied, until the next press
    fixed: [], // [{ pressed, kind }] presses that accepted advice fixed
    held: new Set(), open: new Set(),
    waiting: null, // press time of the tap-hold key being judged
  };
  return {
    mount: () => mount(t),
    update: (state) => update(t, state),
    attach(engine) { t.typing = engine; },
    use: (next) => use(t, next),
    redraw() { showGot(t); showLog(t); },
    forget: () => forget(t),
    /** Keeps the reason on screen and says to try again. */
    askRetry(message, fix) { t.retry = message; t.fixed.push(fix); },
  };
}

const entries = (t) => [...t.frozen, ...t.cards.slice(t.frozen.length).map((card) => ({ card, lines: t.lines, config: t.config }))];

function receive(t, sent) {
  for (const [name, press] of sent) {
    if (!press) { t.held.delete(name); continue; }
    const mods = [...t.held].filter((m) => MODIFIERS.includes(m));
    // A modifier joins the key that follows it: show "Ctrl + C", not two.
    const last = t.got[t.got.length - 1];
    if (mods.length && last?.every((n) => mods.includes(n))) last.push(name);
    else t.got.push([...mods, name]);
    t.held.add(name);
  }
  t.got = t.got.slice(-8);
}

function showGot(t) {
  const box = $('got');
  box.dataset.sent = t.got.map((names) => names.join('+')).join(' ');
  if (!t.got.length) return box.replaceChildren(nothing(t));
  box.replaceChildren(...t.got.map((names) => el('kbd', {}, names.map((n) => label(n, t.app.ui.layout)).join(' + '))));
}

/** Why the computer has nothing from the latest try. */
function nothing(t) {
  const now = burst(t);
  if (!now.length) return 'まだありません';
  if (now.some((c) => c.kind === 'undecided' && c.released === null)) return 'まだ待っています';
  const layer = now.find((c) => c.kind === 'hold' && t.config.base[c.key]?.holdLayer);
  return layer ? switchOnly(layer.key, t.app.ui.layout) : '何も届きません';
}

/** The latest key, and the tap-hold key it was typed with. */
function burst(t) {
  const now = t.cards.slice(t.frozen.length);
  const last = now[now.length - 1];
  if (!last) return [];
  const partner = now.slice(-4, -1).reverse().find((c) => ['tap', 'hold', 'undecided'].includes(c.kind) && (c.released === null || c.released > last.pressed));
  return partner ? [partner, last] : [last];
}

function showReason(t) {
  const { layout } = t.app.ui;
  const said = burst(t).map((c) => [label(c.key, layout), humanize(c.because, layout)]);
  const text = said.map((pair) => pair.join(' ')).join('\n');
  const box = $('reason');
  if (box.dataset.text === text || (t.retry && !said.length)) return;
  box.dataset.text = text;
  box.replaceChildren(...said.map(([key, why]) => el('p', {}, el('kbd', {}, key), why)));
}

function showPending(t, pending, down) {
  const card = t.cards.findLast((c) => c.kind === 'undecided' && c.released === null && down.includes(c.key));
  const action = card && t.config.base[card.key];
  const box = $('pending');
  if (pending === null || !action?.after) { t.waiting = null; box.hidden = true; return; }
  if (t.waiting === card.pressed) return;
  t.waiting = card.pressed;
  box.hidden = false;
  $('pending-text').textContent = `${label(card.key, t.app.ui.layout)} を判定中… ${action.after}ミリ秒を超えると「押し続けた」扱い`;
  const fill = $('pending-fill');
  fill.style.transition = 'none';
  fill.style.transform = `scaleX(${Math.max(0, 1 - pending / action.after)})`;
  void fill.offsetWidth;
  fill.style.transition = `transform ${pending}ms linear`;
  fill.style.transform = 'scaleX(1)';
}

function showLog(t) {
  const context = { app: t.app, open: t.open, redraw: () => showLog(t) };
  const rows = entries(t).slice(-10).reverse().map((entry, number) => logRow(context, entry, number));
  $('log').replaceChildren(...(rows.length ? rows : [el('li', { class: 'empty' }, '試すと、ここに1キーずつ残ります。')]));
}

function update(t, state) {
  t.cards = state.cards;
  t.down = state.down;
  receive(t, state.sent);
  showGot(t);
  showReason(t);
  showPending(t, state.pending, state.down);
  showLog(t);
  showOffer({ app: t.app, typing: t.typing, cards: t.cards, first: t.frozen.length, lines: t.lines, config: t.config, retry: t.retry, fixed: t.fixed });
}

function forget(t) {
  t.frozen = [];
  t.got = [];
  t.retry = null;
  t.fixed = [];
  t.held.clear();
  t.open.clear();
  t.app.ui.marked = null;
  t.typing.forget();
  t.app.render();
}

function mount(t) {
  $('try-listener').replaceChildren(listener({
    id: 'try', className: 'big', name: 'ここで試す', content: 'ここをクリックして、キーを押す', layout: () => t.app.ui.layout,
    onKey: (name, press) => {
      // A press with every key up starts a new try.
      if (press && !t.down.length) { t.got = []; t.retry = null; }
      t.typing.key(name, press);
    },
    onStop: () => t.typing.releaseAll(),
  }));
  $('forget').addEventListener('click', () => forget(t));
  showLog(t);
}

/** A changed configuration: what was typed keeps its old explanation. */
function use(t, next) {
  if (next === t.config) return;
  t.typing.releaseAll();
  t.frozen = entries(t);
  t.got = [];
  t.held.clear();
  t.config = next;
  t.lines = ruleLines(next);
  t.typing.use(next);
}
