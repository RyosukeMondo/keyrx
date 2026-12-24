// The indented sentences of "while this key is held".
import { el, button } from './dom.js';
import { listenTo } from './capture.js';
import { physicalGroups } from './picker.js';
import { ownerOf } from './store.js';
import { slot, fromList, lists } from './editor.js';
import { label, combo, layerTitle } from './words.js';

function addToLayer(app, layer, names) {
  const from = app.ui.from;
  app.store.set({ layer, key: from }, names.length === 1 && names[0] === from ? null : { keys: names });
  app.ui.from = null;
  app.render();
  listenTo('try');
}

function chooseFrom(app, layer, names) {
  const key = names[names.length - 1];
  if (key === ownerOf(layer)) {
    app.notice('押し続けているキーそのものは使えません');
    return listenTo('layer-from');
  }
  app.ui.from = key;
  app.render();
  listenTo('layer-to');
}

function newLine(app, layer) {
  const { from, layout } = app.ui;
  const chosen = (names) => chooseFrom(app, layer, names);
  const to = (names) => addToLayer(app, layer, names);
  return el('li', { class: 'sentence sub adding' }, 'その間、',
    slot(app, { id: 'layer-from', value: from && label(from, layout), blank: '変えるキー', name: 'その間に押すキー（変えるキー）', onKeys: chosen }),
    ' は ',
    from
      ? slot(app, { id: 'layer-to', blank: '出したいキー', name: 'その間に出すキー（出したいキー）', onKeys: to })
      : el('span', { class: 'ghost' }, '出したいキー'),
    lists(fromList(app, { title: 'その間に押すキー', text: '変えるキー', done: chosen, groups: physicalGroups(layout) }),
      from && fromList(app, { title: 'その間に出すキー', text: '出したいキー', combos: true, done: to })));
}

export function layerLines(app, layer) {
  const { layout } = app.ui;
  const rules = Object.entries(app.store.config.layers[layer] ?? {});
  const remove = (from) => button('消す', () => { app.store.set({ layer, key: from }, null); app.render(); }, { class: 'quiet', 'aria-label': `${label(from, layout)} の文を消す` });
  const lines = rules.map(([from, action]) => el('li', { class: 'sentence sub' }, 'その間、',
    el('kbd', {}, label(from, layout)), ' は ', el('kbd', {}, combo(action.keys, layout)), remove(from)));
  return el('ul', { class: 'layer', 'aria-label': layerTitle(layer, layout) }, lines, newLine(app, layer),
    !rules.length && el('li', { class: 'hint' }, '下の行を1つ決めると、別のキー配置が働きます'));
}
