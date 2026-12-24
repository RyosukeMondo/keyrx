// The sentence being written: blanks are filled by pressing or picking a key.
import { el, button } from './dom.js';
import { listener, listenTo } from './capture.js';
import { pick, physicalGroups } from './picker.js';
import { layerOf, ownerOf } from './store.js';
import { label, combo, layerTitle, MODIFIERS } from './words.js';

const HOLDABLE = MODIFIERS.slice(0, 8);

export function createEditor(app) {
  const { store, ui } = app;
  const layout = () => ui.layout;

  function slot({ id, value, name, onKeys, extra }) {
    return el('span', { class: 'slot-wrap' },
      listener({ id, className: value ? 'slot' : 'slot blank', content: value ?? '？', name, layout, onCommit: onKeys }),
      extra);
  }

  const fromList = (title, combos, done, groups) => button('一覧', async () => {
    const names = await pick({ title, combos, layout: ui.layout, groups });
    if (names) done(names);
  }, { class: 'from-list', 'aria-label': `${title}（一覧から選ぶ）` });

  /* Writing a rule. Each ends by moving the keyboard to the try area. */
  function setOutput(key, names) {
    const action = names.length === 1 && names[0] === key ? null : { keys: names };
    store.set({ layer: null, key }, action);
    app.render();
    listenTo('try');
  }

  function setTap(key, action, names) {
    if (names.length !== 1) return app.notice('軽く押した時のキーは1つだけです');
    store.set({ layer: null, key }, { ...action, tap: names[0] });
    app.render();
    listenTo('try');
  }

  function setHold(key, hold) {
    const current = store.config.base[key];
    const tap = current?.tap ?? (current?.keys?.length === 1 ? current.keys[0] : key);
    const next = { tap, after: current?.after ?? ui.after, ...hold };
    store.set({ layer: null, key }, next);
    ui.holdOpen = false;
    ui.from = null;
    app.render();
    listenTo(hold.holdLayer ? 'layer-from' : 'try');
  }

  function holdKey(key, names) {
    if (names.length === 1 && HOLDABLE.includes(names[0])) return setHold(key, { hold: names[0] });
    app.notice('押し続けた時は Ctrl・Shift・Alt・Win か、別のキー配置を選びます');
    listenTo('slot-hold');
  }

  function dropHold(key) {
    const action = store.config.base[key];
    ui.holdOpen = false;
    if (action?.after) store.set({ layer: null, key }, action.tap && action.tap !== key ? { keys: [action.tap] } : null);
    app.render();
  }

  function simple(key, action) {
    return el('p', { class: 'sentence' },
      el('kbd', {}, label(key, ui.layout)), ' を押すと、',
      slot({ id: 'slot-out', value: action && combo(action.keys, ui.layout), name: '押した時に出すキー', onKeys: (n) => setOutput(key, n),
        extra: fromList('出すキーを選ぶ', true, (n) => setOutput(key, n)) }),
      ' になる');
  }

  function wait(key, action) {
    const change = (event) => {
      ui.after = Math.min(2000, Math.max(50, Math.round(Number(event.target.value) || 200)));
      if (action) store.set({ layer: null, key }, { ...action, after: ui.after });
      app.render();
    };
    return el('input', { type: 'number', id: 'after', min: 50, max: 2000, step: 10, value: action?.after ?? ui.after, 'aria-label': '境目のミリ秒', onchange: change });
  }

  function holdSlot(key, action) {
    const value = action?.holdLayer ? '押している間だけ別のキー配置' : action?.hold && label(action.hold, ui.layout);
    const choices = el('span', { class: 'choices' },
      HOLDABLE.slice(0, 4).map((m) => button(label(m, ui.layout), () => setHold(key, { hold: m }), { 'aria-pressed': String(action?.hold === m) })),
      button('押している間だけ別のキー配置', () => setHold(key, { holdLayer: layerOf(key) }), { id: 'choose-layer', 'aria-pressed': String(Boolean(action?.holdLayer)) }),
      fromList('押し続けた時のキー', false, (n) => holdKey(key, n), [['修飾キー', HOLDABLE]]));
    const blank = slot({ id: 'slot-hold', value, name: '押し続けた時の働き', onKeys: (n) => holdKey(key, n) });
    return { blank, choices };
  }

  function tapHold(key, action) {
    const tap = action?.tap ?? (store.config.base[key]?.keys?.[0] ?? key);
    const hold = holdSlot(key, action?.after ? action : null);
    const tapAction = action?.after ? action : null;
    return [el('p', { class: 'sentence' },
      el('kbd', {}, label(key, ui.layout)), ' を軽く押すと ',
      tapAction
        ? slot({ id: 'slot-tap', value: label(tap, ui.layout), name: '軽く押した時のキー', onKeys: (n) => setTap(key, tapAction, n), extra: fromList('軽く押した時のキー', false, (n) => setTap(key, tapAction, n)) })
        : el('kbd', {}, label(tap, ui.layout)),
      '、', wait(key, tapAction), ' ミリ秒より長く押し続けると ', hold.blank),
    hold.choices];
  }

  function addToLayer(layer, from, names) {
    store.set({ layer, key: from }, names.length === 1 && names[0] === from ? null : { keys: names });
    ui.from = null;
    app.render();
    listenTo('try');
  }

  function chooseFrom(layer, names) {
    if (names[names.length - 1] === ownerOf(layer)) {
      app.notice('押し続けているキーそのものは使えません');
      return listenTo('layer-from');
    }
    ui.from = names[names.length - 1];
    app.render();
    listenTo('layer-to');
  }

  function newLine(layer) {
    const to = (n) => addToLayer(layer, ui.from, n);
    return el('li', { class: 'sentence sub adding' }, 'その間、',
      slot({ id: 'layer-from', value: ui.from && label(ui.from, ui.layout), name: 'その間に押すキー', onKeys: (n) => chooseFrom(layer, n),
        extra: fromList('その間に押すキー', false, (n) => chooseFrom(layer, n), physicalGroups(ui.layout)) }),
      ' は ',
      ui.from
        ? slot({ id: 'layer-to', name: 'その間に出すキー', onKeys: to, extra: fromList('その間に出すキー', true, to) })
        : el('span', { class: 'ghost' }, '？'));
  }

  function layerLines(layer) {
    const rules = Object.entries(store.config.layers[layer] ?? {});
    const lines = rules.map(([from, action]) => el('li', { class: 'sentence sub' }, 'その間、',
      el('kbd', {}, label(from, ui.layout)), ' は ', el('kbd', {}, combo(action.keys, ui.layout)),
      button('消す', () => { store.set({ layer, key: from }, null); app.render(); }, { class: 'quiet', 'aria-label': `${label(from, ui.layout)} の文を消す` })));
    return el('ul', { class: 'layer', 'aria-label': layerTitle(layer, ui.layout) }, lines, newLine(layer),
      !rules.length && el('li', { class: 'hint' }, '下の行を1つ決めると、別のキー配置が働きます'));
  }

  return function render() {
    const box = document.getElementById('sentence');
    const key = ui.key;
    if (!key) return box.replaceChildren(el('p', { class: 'sentence idle' }, '例: ', el('kbd', {}, 'Caps'), ' を押すと、', el('kbd', {}, 'Esc'), ' になる'));
    const action = store.config.base[key];
    const held = ui.holdOpen || Boolean(action?.after);
    const parts = held ? tapHold(key, action) : [simple(key, action)];
    const toggle = held
      ? button('押し続けた時の働きをやめる', () => dropHold(key), { class: 'quiet' })
      : button('＋ 押し続けた時は別の働きにする', () => { ui.holdOpen = true; app.render(); listenTo('slot-hold'); }, { id: 'add-hold', class: 'quiet' });
    box.replaceChildren(...parts, action?.holdLayer ? layerLines(action.holdLayer) : '', el('p', { class: 'more' }, toggle));
  };
}
