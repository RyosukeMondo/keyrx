// Trying keys: what arrived, why, the log, and help with a tap-hold misfire.
import { el, button } from './dom.js';
import { listener } from './capture.js';
import { ruleAt, ruleId } from './store.js';
import { label, humanize, ruleLines } from './words.js';
import { MODIFIERS } from './words.js';

const $ = (id) => document.getElementById(id);
const NEAR_HOLD = 100; // ms past the limit: probably meant as a tap
const NEAR_TAP = 40; // ms before the limit: maybe meant as a hold

export function createTrial(app) {
  const { store, ui } = app;
  let typing = null;
  let frozen = []; // cards judged by earlier configurations
  let cards = [];
  let lines = new Map();
  let config = store.config;
  let got = []; // [{ names }] the computer received
  const held = new Set();
  const open = new Set();
  let waiting = null; // the tap-hold key that is down: { key, at, after }

  const entries = () => [...frozen, ...cards.slice(frozen.length).map((card) => ({ card, lines, config }))];

  function receive(sent) {
    for (const [name, press] of sent) {
      if (!press) { held.delete(name); continue; }
      const mods = [...held].filter((m) => MODIFIERS.includes(m));
      // A modifier joins the key that follows it: show "Ctrl + C", not two.
      const last = got[got.length - 1];
      if (mods.length && last?.every((n) => mods.includes(n))) last.push(name);
      else got.push([...mods, name]);
      held.add(name);
    }
    got = got.slice(-8);
  }

  function showGot() {
    const box = $('got');
    box.dataset.sent = got.map((names) => names.join('+')).join(' ');
    if (!got.length) return box.replaceChildren(cards.length > frozen.length ? '何も届いていません' : 'まだありません');
    box.replaceChildren(...got.map((names) => el('kbd', {}, names.map((n) => label(n, ui.layout)).join(' + '))));
  }

  /** The latest key, and the tap-hold key it was typed with. */
  function burst() {
    const now = cards.slice(frozen.length);
    const last = now[now.length - 1];
    if (!last) return [];
    const with_ = now.slice(-4, -1).reverse().find((c) => ['tap', 'hold', 'undecided'].includes(c.kind) && (c.released === null || c.released > last.pressed));
    return with_ ? [with_, last] : [last];
  }

  function showReason() {
    const text = burst().map((c) => `${label(c.key, ui.layout)}: ${humanize(c.because, ui.layout)}`);
    const box = $('reason');
    if (box.dataset.text === text.join('\n')) return;
    box.dataset.text = text.join('\n');
    box.replaceChildren(...text.map((t) => el('p', {}, t)));
  }

  function showPending(pending, down) {
    const card = cards.findLast((c) => c.kind === 'undecided' && c.released === null && down.includes(c.key));
    const action = card && config.base[card.key];
    const box = $('pending');
    if (pending === null || !action?.after) { waiting = null; box.hidden = true; return; }
    if (waiting === card.pressed) return;
    waiting = card.pressed;
    box.hidden = false;
    $('pending-text').textContent = `${label(card.key, ui.layout)} を判定中… ${action.after}ミリ秒を超えると「押し続けた」扱い`;
    const fill = $('pending-fill');
    fill.style.transition = 'none';
    fill.style.transform = `scaleX(${Math.max(0, 1 - pending / action.after)})`;
    void fill.offsetWidth;
    fill.style.transition = `transform ${pending}ms linear`;
    fill.style.transform = 'scaleX(1)';
  }

  /** A new limit that would have judged this press the other way, if close. */
  function proposal(card, action) {
    const took = (card.released - card.pressed) / 1000;
    const byTime = card.because.startsWith('押し続けた扱い: 境目');
    if (card.kind === 'hold' && byTime && took < action.after + NEAR_HOLD) return { took, after: Math.ceil((took + 20) / 10) * 10, want: 'tap' };
    if (card.kind === 'tap' && action.after - took <= NEAR_TAP) return { took, after: Math.floor((took - 20) / 10) * 10, want: 'hold' };
    return null;
  }

  function findOffer() {
    const index = cards.findLastIndex((c, i) => i >= frozen.length && (c.kind === 'tap' || c.kind === 'hold'));
    const card = cards[index];
    const at = card && card.released !== null && index >= cards.length - 2 && lines.get(card.line);
    const action = at && ruleAt(config, at);
    const offer = action?.after && proposal(card, action);
    if (!offer || offer.after < 50) return null;
    const next = structuredClone(config);
    next.base[at.key].after = offer.after;
    return typing.compare(next)[index]?.kind === offer.want ? { ...offer, at, action } : null;
  }

  function showOffer() {
    const offer = findOffer();
    const box = $('offer');
    if (!offer) return box.replaceChildren();
    const [meant, result] = offer.want === 'tap' ? ['軽く押した', '軽く押した'] : ['押し続けた', '押し続けた'];
    box.replaceChildren(el('div', { class: 'offer' },
      el('p', {}, `${meant}つもりでしたか？（押していた時間 ${Math.round(offer.took)}ミリ秒）境目を ${offer.action.after} → ${offer.after} ミリ秒にすると、今の入力は「${result}」になります。`),
      button(`境目を ${offer.after} ミリ秒にする`, () => {
        ui.after = offer.after;
        store.set(offer.at, { ...offer.action, after: offer.after });
        app.render();
      }, { id: 'accept-offer' })));
  }

  function logRow(entry, number) {
    const { card } = entry;
    const id = `${card.pressed}-${card.key}`;
    const at = entry.lines.get(card.line);
    const toggle = () => {
      if (open.delete(id)) ui.marked = null;
      else { open.add(id); ui.marked = at ? ruleId(at) : null; }
      showLog();
      app.render();
      document.querySelector(`[data-card="${id}"]`)?.focus();
    };
    const out = card.sent.length ? card.sent.map((n) => label(n, ui.layout)).join(' + ') : '—';
    const kind = { tap: '軽く押した', hold: '押し続けた', rule: '文どおり', unchanged: '刻印どおり', nothing: '何もなし', undecided: '判定中' }[card.kind];
    return el('li', { value: number },
      button([el('kbd', {}, label(card.key, ui.layout)), el('span', { class: 'arrow' }, '→'), el('span', { class: 'out' }, out), el('span', { class: 'kind' }, kind)], toggle, { class: 'row', 'aria-expanded': String(open.has(id)), 'data-card': id }),
      open.has(id) && detail(card, at));
  }

  function detail(card, at) {
    const changed = at && JSON.stringify(ruleAt(store.config, at)) === undefined;
    const note = !at ? 'このキーに関係する文はありません。' : changed ? '原因の文は、その後消されました。' : '原因の文は「いまの設定」で印を付けています。';
    return el('div', { class: 'detail' },
      el('p', {}, humanize(card.because, ui.layout)),
      el('ol', {}, card.steps.map((s) => el('li', {}, el('time', {}, `${Math.round((s.at - card.pressed) / 1000)}ms`), humanize(s.text, ui.layout)))),
      el('p', { class: 'note' }, note));
  }

  function showLog() {
    const all = entries().slice(-10).reverse();
    const rows = all.map(logRow);
    $('log').replaceChildren(...(rows.length ? rows : [el('li', { class: 'empty' }, '試すと、ここに1キーずつ残ります。')]));
  }

  function update(state) {
    cards = state.cards;
    receive(state.sent);
    showGot();
    showReason();
    showPending(state.pending, state.down);
    showLog();
    showOffer();
  }

  function mount() {
    $('try-listener').replaceChildren(listener({
      id: 'try', className: 'big', name: 'ここで試す', content: 'ここをクリックして、キーを押す', layout: () => ui.layout,
      onKey: (name, press) => typing.key(name, press),
      onStop: () => typing.releaseAll(),
    }));
    $('forget').addEventListener('click', () => {
      frozen = []; got = []; held.clear(); open.clear(); ui.marked = null;
      typing.forget();
      app.render();
    });
    showLog();
  }

  return {
    mount,
    update,
    attach(engine) { typing = engine; },
    /** A changed configuration: what was typed keeps its old explanation. */
    use(next) {
      if (next === config) return;
      typing.releaseAll();
      frozen = entries();
      got = []; held.clear();
      config = next;
      lines = ruleLines(next);
      typing.use(next);
    },
    redraw() { showGot(); showLog(); },
  };
}
