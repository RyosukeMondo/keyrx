// The sentence being written: blanks are filled by pressing or picking a key.
// Every function takes `app` = { store, ui, render, notice }.
import { el, button } from './dom.js';
import { listener, listenTo } from './capture.js';
import { pick, physicalGroups } from './picker.js';
import { layerOf } from './store.js';
import { label, combo, MODIFIERS } from './words.js';
import { layerLines } from './layer.js';

export function slot(app, { id, value, name, onKeys, blank = '？' }) {
  return listener({ id, className: value ? 'slot' : 'slot blank', content: value ?? blank, name, layout: () => app.ui.layout, onCommit: onKeys });
}

/** The "pick from a list" links, kept after the sentence so it reads whole. */
export const lists = (...links) => el('span', { class: 'lists' }, '一覧から選ぶ:', ...links.filter(Boolean));

export const fromList = (app, { title, done, combos, groups, text = title }) => button(text, async () => {
  const names = await pick({ title, combos, layout: app.ui.layout, groups });
  if (names) done(names);
}, { class: 'from-list', 'aria-label': `${title}（一覧から選ぶ）` });

/** What a short press sends once the key also has a hold. */
function tapOf(app, key) {
  const action = app.store.config.base[key];
  if (action?.after) return action.tap;
  return action?.keys?.length === 1 ? action.keys[0] : key;
}

/* Writing a rule. Each ends by moving the keyboard to the try area. */
function finish(app, at, action, next = 'try') {
  app.ui.same = false;
  app.store.set(at, action);
  app.render();
  listenTo(next);
}

function setOutput(app, key, names) {
  const action = names.length === 1 && names[0] === key ? null : { keys: names };
  if (!action && !app.store.config.base[key]) {
    app.ui.same = true;
    app.render();
    return listenTo('slot-out');
  }
  finish(app, { layer: null, key }, action);
}

function setTap(app, key, action, names) {
  if (names.length !== 1) return app.notice('軽く押した時のキーは1つだけです');
  finish(app, { layer: null, key }, { ...action, tap: names[0] });
}

function setHold(app, key, hold) {
  const after = app.store.config.base[key]?.after ?? app.ui.after;
  const next = { tap: tapOf(app, key), after, ...hold };
  Object.assign(app.ui, { holdOpen: false, from: null });
  finish(app, { layer: null, key }, next, hold.holdLayer ? 'layer-from' : 'try');
}

function holdKey(app, key, names) {
  if (names.length === 1 && MODIFIERS.includes(names[0])) return setHold(app, key, { hold: names[0] });
  app.notice('押し続けた時は Ctrl・Shift・Alt・Win か、別のキー配置を選びます');
  listenTo('slot-hold');
}

function dropHold(app, key) {
  const action = app.store.config.base[key];
  app.ui.holdOpen = false;
  if (action?.after) app.store.set({ layer: null, key }, action.tap && action.tap !== key ? { keys: [action.tap] } : null);
  app.render();
}

function simple(app, key, action) {
  const done = (names) => setOutput(app, key, names);
  const value = action && combo(action.keys, app.ui.layout);
  return [el('p', { class: 'sentence' },
    el('kbd', {}, label(key, app.ui.layout)), ' を押すと、',
    slot(app, { id: 'slot-out', value, name: `押した時に出すキー ${value ?? '未定'}`, onKeys: done }),
    ' になる'),
  app.ui.same && el('p', { class: 'same', role: 'status' }, '同じキーなので、何も変わりません。別のキーを押すか、押し続けた時の働きを足してください'),
  lists(fromList(app, { title: '出すキーを選ぶ', text: '出すキー', combos: true, done }))];
}

function limit(app, key, action) {
  const change = (event) => {
    app.ui.after = Math.min(2000, Math.max(50, Math.round(Number(event.target.value) || 200)));
    if (action) app.store.set({ layer: null, key }, { ...action, after: app.ui.after });
    // Later: this runs while focus is still on its way to the next control.
    setTimeout(app.render);
  };
  return el('input', { type: 'number', id: 'after', min: 50, max: 2000, step: 10, value: action?.after ?? app.ui.after, 'aria-label': '境目のミリ秒', onchange: change });
}

function holdChoices(app, key, action) {
  const choice = (text, hold, pressed, props = {}) => button(text, () => setHold(app, key, hold), { ...props, 'aria-pressed': String(Boolean(pressed)) });
  return el('span', { class: 'choices' },
    MODIFIERS.slice(0, 4).map((m) => choice(label(m, app.ui.layout), { hold: m }, action?.hold === m)),
    choice('押している間だけ別のキー配置', { holdLayer: layerOf(key) }, action?.holdLayer, { id: 'choose-layer' }),
    fromList(app, { title: '押し続けた時のキー', text: 'ほかの修飾キー', done: (n) => holdKey(app, key, n), groups: [['修飾キー', MODIFIERS]] }));
}

function tapSlot(app, key, action) {
  const name = label(tapOf(app, key), app.ui.layout);
  if (!action) return el('kbd', {}, name);
  return slot(app, { id: 'slot-tap', value: name, name: '軽く押した時のキー', onKeys: (names) => setTap(app, key, action, names) });
}

function tapHold(app, key, action) {
  const set = action?.after ? action : null;
  const value = set?.holdLayer ? '押している間だけ別のキー配置' : set?.hold && label(set.hold, app.ui.layout);
  const blank = slot(app, { id: 'slot-hold', value, name: '押し続けた時の働き', onKeys: (n) => holdKey(app, key, n) });
  return [el('p', { class: 'sentence' },
    el('span', { class: 'clause' }, el('kbd', {}, label(key, app.ui.layout)), ' を軽く押すと ', tapSlot(app, key, set), '、'),
    el('span', { class: 'clause' }, limit(app, key, set), ' ミリ秒より長く押し続けると ', blank)),
  set && lists(fromList(app, { title: '軽く押した時のキー', done: (names) => setTap(app, key, set, names) })),
  holdChoices(app, key, set)];
}

function holdToggle(app, key, held) {
  if (held) return button('押し続けた時の働きをやめる', () => dropHold(app, key), { class: 'quiet' });
  const open = () => { app.ui.holdOpen = true; app.render(); listenTo('slot-hold'); };
  return button('＋ 押し続けた時は別の働きにする', open, { id: 'add-hold', class: 'quiet' });
}

export function renderEditor(app) {
  const box = document.getElementById('sentence');
  const key = app.ui.key;
  if (!key) return box.replaceChildren(el('p', { class: 'sentence idle' }, '例: ', el('kbd', {}, 'Caps'), ' を押すと、', el('kbd', {}, 'Esc'), ' になる'));
  const action = app.store.config.base[key];
  const held = app.ui.holdOpen || Boolean(action?.after);
  const parts = held ? tapHold(app, key, action) : simple(app, key, action);
  box.replaceChildren(...parts.filter(Boolean), action?.holdLayer ? layerLines(app, action.holdLayer) : '', el('p', { class: 'more' }, holdToggle(app, key, held)));
}
