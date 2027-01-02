import { useCallback, useMemo, useState } from 'react';
import { createRoot } from 'react-dom/client';
import init from '../engine/keyrx_web.js';
import { ask, nextAttempt, post, problem, readState } from './api.ts';
import { mac, decode, initial, picture, placeText, type Fault, type Loaded, type Reading, type Sample, type State } from './model.ts';
import { ErrorNote, File } from './File.tsx';
import { Keys, Layers, Reason } from './Keys.tsx';
import { Try } from './Try.tsx';
import '../ui/base.css';
import '../ui/parts.css';
import { PhysicalPicker } from './Physical.tsx';
import { fallback } from './geometry.ts';
import './view.css';
import './studio.css';

const modes: Record<string, string> = {
  remapping: '動作中', paused: '一時停止中', no_profile: '設定なし', plain_keys: '刻印どおりに入力中',
  emergency: '緊急停止中', pass_through: '停止中', standing_by: 'ほかのソフトが動作中',
};
const stamp = (date: number) => new Date(date).toLocaleString('ja-JP', { hour12: false });

interface MapProps {
  read: Loaded;
  revision: number;
  disabled: boolean;
  raised: boolean;
  off: State['rules_off'];
  picked: string | null;
  pick: (key: string) => void;
}

function MapView({ read, revision, disabled, raised, off, picked, pick }: MapProps) {
  const [physical, choose] = useState(fallback);
  const [printed, print] = useState(false);
  const available = read.blocks.findIndex((b) => !off.some((warning) => warning.match === b.match));
  const first = Math.max(0, available);
  const [context, set] = useState({ ...initial, block: first });
  const [sample, change] = useState<Sample | null>(null);
  const show = useCallback((next: Sample | null) => {
    change((old) => next && !next.decision && old ? { ...next, decision: old.decision } : next);
  }, []);
  const base = useMemo(() => picture(read, context), [read, context]);
  const block = read.map.keyboards[context.block];
  if (!block) return null;
  const decision = sample?.decision ?? null;
  const board = sample?.board ?? base;
  const selection = decision?.key ?? picked ?? block.rules.find((r) => r.key !== 'Zenkaku' && r.action.do === 'tap_hold')?.key ??
    block.rules.find((r) => r.key !== 'Zenkaku')?.key ?? 'Space';
  return <main>
    <div className="layout">
      <div className="toolbar">
        <div className="line">
          <PhysicalPicker {...{ physical, choose, revision, disabled, raised }} />
          <div className="seg"><button aria-pressed={!printed} onClick={() => print(false)}>割り当て</button>
            <button aria-pressed={printed} onClick={() => print(true)}>刻印</button></div>
        </div>
        <Try raised={raised} key={revision} revision={revision} text={read.text} context={context} disabled={disabled} show={show} />
      </div>
      <Layers read={read} block={block} board={board} context={context} set={set} />
      {off.some((w) => w.match === block.match) && <p className="issues">このキーボードの決まりは無効です。図には設定上の割り当てを表示しています。</p>}
      <Keys physical={physical} printed={printed} read={read} board={board} block={block} selected={selection} pick={pick} />
    </div>
    <Reason {...{ context, revision, raised, disabled }} reload={message => { void refresh('/preview', message); }} read={read} block={block} index={context.block} board={board} selected={selection} decision={decision} />
  </main>;
}

interface View {
  state: State | null;
  error: Fault | null;
  message: string;
  previous: Reading | null;
  busy: boolean;
  question?: number;
}

function Lines({ places }: { places: State['rules_off'][number]['places'] }) {
  const lines = [...new Set(places.map(placeText))];
  return lines.length ? <details><summary>該当する行を確認 · {lines.length} 件</summary>
    {lines.map((line) => <p key={line}>{line}</p>)}</details> : null;
}

function Page({ state, error, message, previous, busy, question }: View) {
  // Keep a manual choice across reloads. Trial input lives only in MapView.
  const [picked, pick] = useState<string | null>(null);
  const live = state?.live;
  const read = useMemo(() => live ? decode(live) : null, [live]);
  if (error?.offline) return <>
    <header>
      <div className="identity"><span className="logo" aria-hidden="true">K</span><h1>keyrx <span>キーの割り当て</span></h1></div>
      <div className="status"><i className="lamp" />未接続</div>
    </header>
    <ErrorNote fault={error} />
    <p>{mac ? 'メニューバーの K で「変換を開始」を選んでください。' : '「K」が見当たらない場合は、スタートメニューから keyrx を起動してください。'}</p>
  </>;
  if (!state) return error ? <ErrorNote fault={error}/> : <p>設定を確認しています…</p>;
  const file = state.path ?? live?.path ?? state.folder;
  const ready = !state.trial && ['remapping', 'no_profile'].includes(state.mode);
  return <>
    <header>
      <div className="identity"><span className="logo" aria-hidden="true">K</span><h1>keyrx <span>キーの割り当て</span></h1></div>
      <div className="status"><i className={state.mode === 'remapping' ? 'lamp on' : 'lamp'} />{modes[state.mode] ?? state.mode}
        {state.trial && ' · 試用中'}{state.recording && ' · 別の画面が記録中'}</div>
      <span className="version">v{state.version}</span>
      <button onClick={() => { void refresh('/preview'); }} disabled={busy}>ファイルを確認</button>
      <button className="main" onClick={() => { void refresh('/reload'); }} disabled={busy || (!ready && !state.recoverable) || !state.path}>{state.recoverable ? '読み込み直して再開' : '読み込み直す'}</button>
    </header>
    <div className="source">
      <span className="path">{file}</span>
      {live && <span>{stamp(live.loaded_ms)} 読み込み 設定の版 <code>{live.fingerprint}</code></span>}
      <span role="status">{busy ? '確認中…' : message}</span>
    </div>
    {question && <div className="consent reload">
      <strong role="status">読み込み直しの確認待ち</strong>
      <p>別の確認ウィンドウで「はい」か「いいえ」を選んでください。見えないときはタスクバーの K を押します。</p>
      <button onClick={() => cancelReload(question)}>確認を取り消す</button>
    </div>}
    {error && (!state.problem || error.message !== state.problem.message) && <ErrorNote fault={error} />}
    {state.mode !== 'remapping' && state.mode !== 'plain_keys' && live && <p className="issues">キーの入れ替えは停止中です。再開時の割り当てを表示しています。</p>}
    {state.mode === 'remapping' && !state.held && <p className="issues">割り当てが有効なキーボードはありません。</p>}
    {state.rules_off.map((w, i) => <div key={i} className="issues">キーボード「{w.match}」の決まり {w.rules} 件は使えません。{w.because}<Lines places={w.places} /></div>)}
    {state.app_rules_off && <div className="issues">使用中のアプリが分からないため {state.app_rules_off.rules} 件の決まりが無効です。{state.app_rules_off.because}<Lines places={state.app_rules_off.places} /></div>}
    {read?.blocks.length ? <MapView raised={state.raised} revision={state.revision} picked={picked} pick={pick} off={state.rules_off} key={read.loaded_ms + read.fingerprint} read={read}
      disabled={!!error || busy || !ready || !state.present || state.recording} /> :
      <p className="empty">{read ? 'この設定にキーボードの指定はありません。' : 'まだ設定は読み込まれていません。'}
        {!state.path && ' このフォルダーに設定ファイルを保存してください。'}</p>}
    <File state={state} previous={previous} />
  </>;
}

const root = createRoot(document.getElementById('viewer')!);
const view: View = { state: null, previous: null, error: null, message: '', busy: false };
function render() { root.render(<Page {...view} />); }
let pending = 0;
let timer = 0;
let closed = false;
const sameRead = (a: Reading, b: Reading) => a.loaded_ms === b.loaded_ms && a.profile === b.profile && a.fingerprint === b.fingerprint;
function cancelReload(attempt: number) {
  if (view.question !== attempt) return;
  void post('/end', attempt).catch(() => {});
  delete view.question;
  view.busy = false;
  view.message = '読み込み直しを取り消しました。';
  void refresh('/state');
  render();
}

async function refresh(path: '/state' | '/reload' | '/preview', receipt?: string) {
  const generation = ++pending;
  const attempt = nextAttempt();
  if (path === '/reload' && view.state?.raised) {
    window.dispatchEvent(new Event('keyrx-reload'));
    view.question = attempt;
  }
  clearTimeout(timer);
  if (path !== '/state') {
    view.busy = true;
    view.message = '';
    render();
  }
  try {
    const state = path === '/reload'
      ? await ask(path, attempt, view.state?.revision ?? 0, () => !closed && generation === pending)
      : path === '/state' ? await readState() : await post(path);
    if (!state || closed || pending !== generation) return;
    const old = view.state?.live;
    if (old && state.live) {
      if (sameRead(old, state.live)) state.live = old;
      else if (old.fingerprint !== state.live.fingerprint || JSON.stringify(old.blocks) !== JSON.stringify(state.live.blocks)) view.previous = old;
    }
    if (view.state?.disk && state.disk && sameRead(view.state.disk, state.disk)) state.disk = view.state.disk;
    if (path !== '/reload' && state.revision === view.state?.revision && view.state.reload_error) {
      const previous = view.state.reload_error;
      if (previous.reason?.kind === 'cannot_keep' || state.problem) state.reload_error = previous;
      else view.message = '';
    }
    view.state = state;
    view.error = state.reload_error;
    if (path === '/preview') view.message = receipt ?? (state.reload_error?.reason?.kind === 'cannot_keep' ? '反映済み · 控えを保存できませんでした' : '確認しました');
    if (path === '/reload') {
      const applied = state.reload_error?.reason?.kind === 'cannot_keep';
      view.message = applied ? '反映済み · 控えを保存できませんでした' :
        state.reload_error ? '読み込み直せませんでした' : '読み込みました';
    }
  } catch (error) {
    if (pending !== generation) return;
    if (view.question) void post('/end', attempt).catch(() => {});
    view.error = problem(error);
    if (path === '/reload') view.message = '読み込み直せませんでした';
  } finally {
    if (!closed && pending === generation) {
      delete view.question;
      view.busy = false;
      render();
      timer = window.setTimeout(() => { void refresh('/state'); }, document.hidden ? 30000 : 2000);
    }
  }
}

window.addEventListener('pagehide', () => {
  closed = true;
  clearTimeout(timer);
  void post('/close').catch(() => {});
});
document.addEventListener('visibilitychange', () => {
  if (!closed && !document.hidden && !view.busy) void refresh('/state');
});
void init().then(() => refresh('/state'), () => {
  view.error = { message: '画面を準備できませんでした。トレイから開き直してください。' };
  render();
});
