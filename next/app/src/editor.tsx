// Mac file editor. LayoutView and the WASM parser are also used by the
// read-only viewer. Adapt the output controls and review flow of ac278fe9
// (view/Editor.tsx) to the smaller, protected Desktop JIS vocabulary.
import { useEffect, useRef, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { loadEngine, readFile } from './backend/engine.ts';
import { Commit, Difference, Modifiers } from './view/Review.tsx';
import { transfer } from './view/transport.ts';
import { isModifier } from './model/keys.ts';
import type { Keymap, Term } from './model/keymap.ts';
import { createWords } from './words/words.ts';
import menu from '../../settings/menu.json';
import { CurrentLayout, useLayoutDisplay } from './LayoutDisplay.tsx';
import { LayoutView } from './ui/LayoutView.tsx';
import './ui/base.css';
import './ui/parts.css';
import './ui/narrow.css';
import './editor.css';

const words = createWords('ja', 'mac');
const expired = '接続を確認できません。保存結果は K から開き直して確認してください。';
type Mapping = { tap: string; hold: string };
type Position = { layer: string; key: string };
type Change = Position & Mapping;
type FileData = {
  applied?: boolean; warning?: string;
  text: string; file: string; revision: string; restore: boolean;
  editable: Record<string, Record<string, Mapping>>; keys: string[];
};
type Profile = FileData & { map: Keymap };
type Review = {
  ticket: string; before: string; after: string; rules: number; layers: number;
  diffs: (Position & { before: Mapping; after: Mapping })[];
};

async function post<T>(route: '/state' | '/ping' | '/draft' | '/save', data?: string): Promise<T> {
  const result = await transfer<T & { error?: string }>(route, data).catch(() => { throw Error(expired); });
  if (result.error) throw Error(result.error);
  return result;
}

function parse(data: FileData): Profile {
  const result = readFile(data.text);
  if (!result.good) throw Error(result.problems.map(p => p.line + ' 行目 ' + (words.mistake(p.message) ?? p.message)).join(' / '));
  return { ...data, map: result.keymap };
}

const problem = (e: unknown) => e instanceof Error ? e.message : expired;
const place = (p: Position) => p.layer + '・' + p.key;
const describe = (m: Mapping) => words.chord(m.tap.split('+')) + (m.hold === 'none' ? '' : ' ／ 併用 ' + m.hold);
function layerOf(when: Term[]) {
  const term = when[0];
  return !when.length ? 'base' : when.length === 1 && term?.is === 'layer' && term.on ? term.layer : '';
}

function Assignment({ profile, start, stage, cancel }: {
  profile: Profile; start: Change; stage: (op: Change) => void; cancel: () => void;
}) {
  const select = useRef<HTMLSelectElement>(null);
  useEffect(() => { select.current?.focus(); }, []);
  const [tap, set] = useState(start.tap.split('+'));
  const [hold, choose] = useState(start.hold);
  const output = tap.at(-1) ?? '';
  const mods = tap.slice(0, -1);
  const original = profile.editable[start.layer]?.[start.key];
  return <fieldset className="assignment">
    <legend>{place(start)} 変更前 {original && describe(original)}</legend>
    <div className="line">
      <label>単押し
        <select ref={select} value={output} onChange={e => set([...mods, e.target.value])}>
          {profile.keys.filter(k => k === output || !isModifier(k)).map(k =>
            <option key={k} value={k}>{words.key(k) === k ? k : words.key(k) + ' · ' + k}</option>)}
        </select>
      </label>
      <Modifiers mac keys={tap} set={set} />
      <label>併用
        <select value={hold} onChange={e => choose(e.target.value)}>
          <option value="none">なし</option>
          {Object.keys(profile.editable).filter(l => l !== 'base' && l !== start.layer).map(l =>
            <option key={l}>{l}</option>)}
        </select>
      </label>
    </div>
    <div className="line">
      <strong>変更案 {describe({ tap: tap.join('+'), hold })}</strong>
      <button onClick={cancel}>取り消す</button>
      <button className="main" onClick={() => stage({ ...start, tap: tap.join('+'), hold })}>変更案に追加</button>
    </div>
  </fieldset>;
}

function Editor({ initial }: { initial: Profile }) {
  const [current, switchTo] = useState(false);
  const { words: display, selectors } = useLayoutDisplay('mac');
  const [profile, show] = useState(initial);
  const [ops, queue] = useState<Change[]>([]);
  const [editing, edit] = useState<Change | null>(null);
  const [draft, review] = useState<Review | null>(null);
  const [busy, wait] = useState(false);
  const [message, say] = useState('');
  const [error, warn] = useState('');
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => { if (draft) dialog.current?.showModal(); }, [draft]);

  // A background tab must not keep a local listener open indefinitely.
  // No file contents, ticket or input data leave the page with this request.
  const dirty = !!editing || !!ops.length || !!draft;
  useEffect(() => {
    if (!dirty) return;
    let done = false;
    let pending = false;
    async function renew() {
      if (done || pending || document.hidden) return;
      pending = true;
      try { await post('/ping'); }
      catch { if (!done) warn(expired); }
      finally { pending = false; }
    }
    const wake = () => { void renew(); };
    wake();
    const timer = window.setInterval(wake, 60_000);
    document.addEventListener('visibilitychange', wake);
    return () => {
      done = true;
      window.clearInterval(timer);
      document.removeEventListener('visibilitychange', wake);
    };
  }, [dirty]);

  function stage(op: Change) {
    const list = ops.filter(o => place(o) !== place(op));
    const before = profile.editable[op.layer]?.[op.key];
    if (before?.tap !== op.tap || before.hold !== op.hold) list.push(op);
    queue(list);
    edit(null);
    warn('');
    say('');
  }

  async function request(action: 'reload' | 'draft' | 'save' | 'undo') {
    if (busy) return;
    wait(true);
    warn('');
    say('');
    try {
      if (action === 'draft') {
        const data = JSON.stringify({ revision: profile.revision, changes: ops.length ? ops : 'restore' });
        review(await post<Review>('/draft', data));
      } else {
        if (action === 'save' && !draft) return;
        const ticket = action === 'undo'
          ? (await post<Review>('/draft', JSON.stringify({ revision: profile.revision, changes: 'restore' }))).ticket
          : draft?.ticket;
        const data = action === 'reload' ? await post<FileData>('/state') : await post<FileData>('/save', ticket);
        show(parse(data));
        queue([]);
        edit(null);
        const verb = ops.length ? '保存' : '復元';
        if (action === 'reload') say('読み直しました。');
        else if (data.warning) warn(verb + 'しました。' + data.warning);
        else say(verb + (data.applied ? 'して反映しました。' : 'しました。ファイルのみ更新しました。'));
      }
    } catch (e) {
      warn(problem(e));
    } finally {
      if (action !== 'draft') review(null);
      wait(false);
    }
  }

  return <>
    <header>
      <h1>KeyRx · {menu.layout.ja.replace(/…$/, '')}</h1>
      {selectors}
    </header>
    <nav className="sources" aria-label="表示する配列">
      <button aria-pressed={!current} disabled={busy} onClick={() => switchTo(false)}>保存した配列</button>
      <button aria-pressed={current} disabled={busy} onClick={() => switchTo(true)}>使用中の配列</button>
      {current && !!ops.length && <span>未保存の変更案 {ops.length} 件</span>}
    </nav>
    {current && <CurrentLayout words={display} />}
    <div hidden={current}>
    <div className="sources">
      <button disabled={busy || !!editing || !!ops.length} onClick={() => { void request('reload'); }}>ファイルを読み直す</button>
      <button disabled={busy || !!editing || !!ops.length || !profile.restore} onClick={event => { if (event.isTrusted) void request('undo'); }}>ひとつ前に戻す</button>
      <button disabled={busy || !!editing || !!ops.length || !profile.restore} onClick={() => { void request('draft'); }}>復元前に差分を確認</button>
    </div>
    <p className="path">{profile.file}</p>
    {profile.file.includes('/fixture/') && <p className="fixture">試験用の複製 · 現用ファイルには保存しません</p>}
    <p>キーを選んで「編集」→「変更案に追加」→「差分を確認して保存へ」。「バックアップして保存」で使用中の配列にすぐ反映します。</p>
    <section className="review">
      <div className="line">
        <strong>変更案 {ops.length} / 8</strong>
        <span>条件を選び、図のキーを押して編集します。入れ替えは両方のキーを追加してください。</span>
        {!!ops.length && <button disabled={busy} onClick={() => { queue([]); edit(null); warn(''); }}>すべて破棄</button>}
        <button className="main" disabled={busy || !ops.length || !!editing}
          onClick={() => { void request('draft'); }}>差分を確認して保存へ</button>
      </div>
      {ops.map(o => <div key={place(o)} className="line"><kbd>{place(o)}</kbd>{describe(o)}
        <button className="link" disabled={busy || !!editing} onClick={() => queue(ops.filter(c => c !== o))}>外す</button></div>)}
      {editing && <Assignment key={place(editing)} profile={profile} start={editing} stage={stage} cancel={() => edit(null)} />}
      {error && <p role="alert">{error}</p>}
      {!draft && <p role="status">{busy ? '確認中…' : message}</p>}
    </section>
    {!current && <LayoutView name="保存した配列" keymap={profile.map} words={display} controls={(key, when, rule) => {
      const layer = layerOf(when);
      const value = rule && profile.editable[layer]?.[key];
      const staged = ops.find(c => c.layer === layer && c.key === key);
      return <div className="line">
        <strong>{when.length ? words.phrase(profile.map, when) : '基本'} · {words.key(key)}</strong>
        {value ? <>
          <span>{describe(value)}</span>
          <button className="main" disabled={busy || !!editing || (!staged && ops.length >= 8)}
            onClick={() => { edit(staged ?? { key, layer, ...value }); warn(''); say(''); }}>編集</button>
        </> : <span>保護キー、直接の割り当てなし、または対象外の条件です。</span>}
      </div>;
    }} />}
    </div>
    {draft && <dialog ref={dialog} aria-label="差分の確認" onCancel={e => { e.preventDefault(); if (!busy) review(null); }}>
      <h2>{ops.length ? '保存前の差分' : '復元前の差分'}</h2>
      <p>検証済み {draft.rules} ルール · {draft.layers} 層</p>
      {draft.diffs.map(d => <div className="line" key={place(d)}><kbd>{place(d)}</kbd>
        <del>{describe(d.before)}</del> → <strong>{describe(d.after)}</strong></div>)}
      <details><summary>ファイルの差分</summary><Difference before={draft.before} after={draft.after} /></details>
      <p>確定すると、すぐに使用中の配列に反映します。</p>
      <div className="line">
        <Commit busy={busy} restore={!ops.length} back={() => review(null)} save={() => { void request('save'); }} />
        {busy && <span role="status">反映中…</span>}
      </div>
    </dialog>}
  </>;
}

async function start() {
  await loadEngine();
  const root = document.getElementById('viewer');
  if (!root) return;
  const ui = createRoot(root);
  try {
    const initial = parse(await post<FileData>('/state'));
    ui.render(<Editor initial={initial} />);
  } catch (e) { ui.render(<Unavailable error={problem(e)} />); }
}

function Unavailable({ error }: { error: string }) {
  const { words: display, selectors } = useLayoutDisplay('mac');
  return <>
    <header><h1>KeyRx · 使用中の配列</h1>{selectors}</header>
    <p role="alert">保存した配列を開けません。{error} ファイルを確認して K から開き直してください。</p>
    <CurrentLayout words={display} />
  </>;
}
void start().catch((e: unknown) => { document.body.textContent = problem(e); });
