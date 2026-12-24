// One screen that answers "why did this key come out like that?", and what
// another configuration would have done with the same typing.
import init, { Lab, problems } from '../shared/engine/keyrx_web.js';
import { keyFromCode } from '../shared/keys.js';
import { rows } from './rows.js';
import { SAMPLES } from './samples.js';

const $ = (id) => document.getElementById(id);
const KEYBOARD = '例のキーボード';

const state = { lab: null, first: '', cards: [], other: null, open: 0, recording: false, timer: 0, last: 0 };

const now = () => (state.last = Math.max(state.last, Math.round(performance.now() * 1000)));

function load(config, recording) {
  const lab = new Lab(config, KEYBOARD, true);
  if (recording) lab.load(recording, now());
  state.lab?.free();
  Object.assign(state, { lab, first: config, open: 0 });
  $('config').value = config;
  refresh();
}

/** Works out everything again from the typing and the two configurations. */
function refresh() {
  const text = $('config').value;
  const found = JSON.parse(problems(text));
  const changed = text !== state.first;
  state.cards = JSON.parse(state.lab.cards());
  state.other = changed && !found.length ? JSON.parse(state.lab.cards_with(text)) : null;
  $('problems').replaceChildren(...found.map((p) => {
    const item = document.createElement('li');
    item.textContent = p.line ? `${p.line}行目: ${p.message}` : p.message;
    return item;
  }));
  $('reset').hidden = !changed;
  draw(found);
}

const differs = (a, b) => b && (a.sent.join() !== b.sent.join() || a.kind !== b.kind);

function draw(found) {
  const { cards, other } = state;
  rows($('rows'), cards, other, state.open, (at) => {
    state.open = state.open === at ? -1 : at;
    draw(found);
    $('rows').querySelectorAll('button')[at]?.focus();
  });
  $('empty').hidden = cards.length > 0;
  const changes = other ? cards.filter((card, i) => differs(card, other[i])).length : 0;
  $('summary').textContent = other
    ? `この書き替えで、${cards.length} 回のうち ${changes} 回の結果が変わります`
    : `${cards.length} 回押されました。行を押すと、理由が開きます`;
  gutter(found);
}

/** Line numbers, with the rule of the open key and the wrong lines marked. */
function gutter(found) {
  const card = (state.other ?? state.cards)[state.open];
  const wrong = new Set(found.map((p) => p.line));
  const count = $('config').value.split('\n').length;
  $('gutter').replaceChildren(...Array.from({ length: count }, (_, i) => {
    const line = document.createElement('span');
    line.textContent = `${i + 1}\n`;
    line.className = wrong.has(i + 1) ? 'wrong' : card?.line === i + 1 ? 'rule' : '';
    return line;
  }));
  $('config').rows = count + 1;
}

/** Tells the engine that time passed, exactly when something is due. */
function tick() {
  clearTimeout(state.timer);
  const due = state.lab.next_deadline();
  if (due === undefined) return;
  const wait = Math.max(0, due / 1000 - performance.now()) + 1;
  state.timer = setTimeout(() => {
    state.lab.advance(now());
    refresh();
    tick();
  }, wait);
}

function record(on) {
  if (on === state.recording) return;
  state.recording = on;
  $('record').setAttribute('aria-pressed', String(on));
  $('record').hidden = on;
  $('pad').hidden = !on;
  $('privacy').textContent = on
    ? '記録中です。このページの中だけに残ります。'
    : '記録は止まっています。始めても、このページの中だけに残り、閉じると消えます。';
  if (on) {
    load($('problems').children.length ? state.first : $('config').value);
    $('pad').focus();
  }
}

function type(event, press) {
  const name = keyFromCode(event.code, 'jis');
  if (!name) return;
  event.preventDefault();
  const down = state.down ??= new Set();
  if (press === down.has(name)) return;
  if (press) down.add(name);
  else down.delete(name);
  state.lab.key(now(), name, press);
  state.open = JSON.parse(state.lab.cards()).length - 1;
  refresh();
  tick();
}

function stopTyping() {
  for (const name of state.down ?? []) state.lab.key(now(), name, false);
  state.down?.clear();
  record(false);
  refresh();
}

function save() {
  const url = URL.createObjectURL(new Blob([state.lab.recording(true)], { type: 'text/plain' }));
  const link = Object.assign(document.createElement('a'), { href: url, download: 'keyrx-recording.jsonl' });
  link.click();
  URL.revokeObjectURL(url);
}

async function openFile(file) {
  if (!file) return;
  try {
    load(state.first, await file.text());
  } catch (error) {
    $('summary').textContent = `この記録は開けませんでした: ${error}`;
  }
}

function listen() {
  $('sample').append(...SAMPLES.map((s, i) => new Option(s.name, i)));
  $('sample').onchange = () => {
    const sample = SAMPLES[$('sample').value];
    load(sample.config, sample.recording);
  };
  $('open').onclick = () => $('file').click();
  $('file').onchange = () => openFile($('file').files[0]);
  $('save').onclick = save;
  $('record').onclick = () => record(true);
  $('pad').onkeydown = (event) => type(event, true);
  $('pad').onkeyup = (event) => type(event, false);
  $('pad').onblur = stopTyping;
  $('forget').onclick = () => { state.lab.forget(); state.open = 0; refresh(); };
  $('reset').onclick = () => { $('config').value = state.first; refresh(); };
  $('config').oninput = refresh;
}

/** What was set and typed on the page that opened this one, if any. */
function session() {
  try {
    return window.opener?.keyrxSession?.() ?? null;
  } catch {
    return null; // opened from another site
  }
}

await init();
listen();
const from = session();
$('back').hidden = !from;
$('back').onclick = () => window.close();
$('samples').hidden = Boolean(from);
load(from?.config ?? SAMPLES[0].config, from?.recording ?? SAMPLES[0].recording);
