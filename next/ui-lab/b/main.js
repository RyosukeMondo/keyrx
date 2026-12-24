// Concept B: the configuration is a list of sentences; a key is found by
// pressing it.
import { startTyping } from '../shared/lab.js';
import { toToml } from '../shared/model.js';
import { el, button } from './dom.js';
import { listener, listenTo } from './capture.js';
import { pick, physicalGroups } from './picker.js';
import { createStore } from './store.js';
import { renderEditor } from './editor.js';
import { renderLists } from './lists.js';
import { createTrial } from './trial.js';
import { label } from './words.js';

// What the screen shows besides the configuration.
const ui = { layout: 'jis', key: null, holdOpen: false, from: null, after: 200, search: null, marked: null };
let noticeTimer = null;

const app = {
  ui,
  store: createStore(() => trial.use(app.store.config)),
  notice(text) {
    const box = document.getElementById('notice');
    box.textContent = text;
    clearTimeout(noticeTimer);
    noticeTimer = setTimeout(() => { box.textContent = ''; }, 4000);
  },
  open(key) {
    Object.assign(ui, { key, holdOpen: false, from: null, after: 200 });
    render();
    // A new sentence waits for its blank; an existing one must not be
    // overwritten by the next press, so that press is a trial.
    listenTo(app.store.config.base[key] ? 'try' : 'slot-out');
  },
  render: () => render(),
  /** Forgets the half-made sentence. */
  close() {
    Object.assign(ui, { key: null, holdOpen: false, from: null, marked: null });
  },
  askRetry: (message, fix) => trial.askRetry(message, fix),
  forgetTrials: () => trial.forget(),
};

const trial = createTrial(app);

function renderFinder() {
  const found = (names) => app.open(names[names.length - 1]);
  const fromList = button('一覧から選ぶ', async () => {
    const names = await pick({ title: '変えたいキー', layout: ui.layout, groups: physicalGroups(ui.layout) });
    if (names) found(names);
  }, { class: 'quiet' });
  const content = ui.key ? '別のキーを変える: ここをクリックしてキーを押す' : '変えたいキーを押してください';
  document.getElementById('finder').replaceChildren(
    listener({ id: 'find', className: ui.key ? 'small' : 'prompt', content, name: content, layout: () => ui.layout, onCommit: found }),
    el('p', { class: 'finder-help' }, fromList, el('span', {}, '受付中の欄から抜ける: ほかの場所をクリック、または Shift+Tab')));
}

/** Rebuilt controls keep the keyboard's place. */
function render() {
  const before = document.activeElement;
  const name = before?.getAttribute('aria-label');
  renderFinder();
  renderEditor(app);
  renderLists(app);
  trial.redraw();
  if (!before || before.isConnected) return;
  const same = before.id ? document.getElementById(before.id) : name && document.querySelector(`[aria-label="${CSS.escape(name)}"]`);
  same?.focus({ preventScroll: true });
}

function setLayout(layout, typing) {
  ui.layout = layout;
  typing.layout = layout;
  for (const b of document.querySelectorAll('[data-layout]')) b.setAttribute('aria-pressed', String(b.dataset.layout === layout));
  render();
}

trial.mount();
render();
const typing = await startTyping({ config: app.store.config, layout: ui.layout, onChange: trial.update });
trial.attach(typing);
// ../explain/ reads this session from window.opener.
window.keyrxSession = () => ({ config: toToml(app.store.config), recording: typing.recording(false) });
window.addEventListener('beforeunload', (event) => {
  if (app.store.changes().length) event.preventDefault();
});
for (const b of document.querySelectorAll('[data-layout]')) b.addEventListener('click', () => setLayout(b.dataset.layout, typing));
listenTo('find');
document.body.dataset.ready = 'true';
