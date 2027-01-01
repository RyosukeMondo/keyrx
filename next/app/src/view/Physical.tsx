import { useCallback, useEffect, useRef, useState } from 'react';
import { key_names } from '../engine/keyrx_web.js';
import { ask, nextAttempt, post, problem } from './api.ts';
import { cap, kinds, legend, presets, layoutStatus, restored, units, type Device, type Inventory, type Physical, type Position } from './geometry.ts';
import { words } from './model.ts';

interface Props {
  physical: Physical;
  choose: (p: Physical) => void;
  revision: number;
  disabled: boolean;
  raised: boolean;
}

function Register({ device, revision, disabled, raised, add }: Omit<Props, 'physical' | 'choose'> & { device: Device | undefined; add: (keys: string[]) => void }) {
  const current = useRef(0);
  const [mode, set] = useState('off');
  const [note, say] = useState('');
  const ready = mode === 'ready';
  const end = useCallback(() => {
    const id = current.current;
    current.current = 0;
    if (id) void post('/end', id).catch(() => {});
  }, []);
  const stop = useCallback(() => { end(); set('off'); }, [end]);
  useEffect(() => {
    const hidden = () => { if (document.hidden) stop(); };
    document.addEventListener('visibilitychange', hidden);
    window.addEventListener('pagehide', end);
    return () => { end(); document.removeEventListener('visibilitychange', hidden); window.removeEventListener('pagehide', end); };
  }, [end, stop]);
  async function start() {
    if (!device || !document.hasFocus() || document.hidden) return;
    const id = ready ? current.current : nextAttempt();
    current.current = id;
    const live = () => current.current === id;
    say('');
    try {
      if (!ready) {
        set('asking');
        const ok = await ask('/prepare', id, revision, live);
        if (!ok || !live()) return;
        if (ok.again) {
          set('ready');
          window.setTimeout(() => { if (live() && document.querySelector('.register .ready')) stop(); }, ok.remaining);
          return;
        }
      }
      if (!document.hasFocus() || document.hidden || disabled) return stop();
      set('on');
      await post('/register', id, revision, device);
      const result = await ask('/row', id, revision, live);
      if (live() && result) { add(result.row); stop(); }
    } catch (error) {
      if (live()) { stop(); say(problem(error).message); }
    }
  }
  return <div className="line register">
    {(ready || mode === 'off') && <button className={mode} disabled={!device || disabled} onClick={() => { void start(); }}>
      {ready ? '登録用の窓を開く' : '⌨ 順に押して登録'}</button>}
    {mode !== 'off' && <button onClick={stop}>登録を中止</button>}
    <span role="status">{note || (mode === 'on' ? '登録窓をクリックして開始。もう一度クリックで確定。窓を離れると中止します。' :
      ready ? '許可されました。20 秒以内に開始してください。' : mode === 'asking' && raised ? '別のウィンドウで確認待ちです。' :
      '登録中は変換を最長 1 分休みます。')}</span>
  </div>;
}

function Builder({ physical, choose, revision, disabled, raised, inventory, close }: Props & { inventory: Inventory; close: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => { dialog.current?.showModal(); }, []);
  const { devices, saved } = inventory;
  // Never silently bind a saved picture to a different (or the sole) device.
  const [device, select] = useState(saved?.id ? -2 : !saved && devices.length === 1 ? 0 : -1);
  const [shape, set] = useState(physical);
  const [index, pick] = useState<[number, number]>([0, 0]);
  const [i, j] = index;
  const { kind, rows } = shape;
  const [notice, say] = useState('');
  const [manual, manualKey] = useState('Escape');
  const current = rows[i]?.[j];
  const names = (JSON.parse(key_names()) as string[]).filter(k => k !== 'Zenkaku');
  function replace(next: Position[][], fresh = false) {
    set({ ...shape, kind: fresh ? 'custom' : kind, rows: next });
  }
  function add(keys: string[]) {
    const next = structuredClone(rows);
    const row = next.at(-1);
    if (!row) return;
    let duplicate = false;
    for (const name of keys) {
      if (name !== 'gap' && next.flat().some(c => c[0] === name)) duplicate = true;
      else row.push(cap(name));
    }
    replace(next);
    pick([next.length - 1, row.length - 1]);
    say(duplicate ? '登録済みのキーは重複して追加しません。' : '');
  }
  function correct(value: Position | null) {
    const next = structuredClone(rows);
    next[i]?.splice(j, 1, ...value ? [value] : []);
    replace(next);
  }
  async function save() {
    const layout = { ...shape, rows: rows.filter(row => row.length), id: devices[device]?.id ?? '' };
    try {
      await post('/layout', nextAttempt(), revision, { ...layout, selected: devices[device] });
      choose(layout);
      close();
    } catch (error) { say(problem(error).message); }
  }
  return <dialog className="studio physical" aria-label="物理配列" ref={dialog} onCancel={close}>
    <div className="line"><h2>キーボードの形</h2><span className="hint">保存するのは画面の図です。機器ごとの割り当ては変更しません。</span></div>
    <div className="line">
      <select value={device} aria-label="対象の機器" onChange={e => select(+e.target.value)}>
        {saved?.id && <option value={-2} disabled>登録先を選択してください</option>}
        <option value={-1}>機器を指定しない（共通の図）</option>
        {devices.map((d, n) => <option value={n} key={n}>{n + 1} · {d.label} · {d.id.slice(-5)}</option>)}
      </select>
      <span className="hint">{layoutStatus(inventory)}</span>
      {saved && <small>保存済み · {kinds[saved.kind]}{saved.id && ' · 末尾 ' + saved.id.slice(-5)}</small>}
    </div>
    <div className="line">
      {Object.entries(presets).map(([name, template]) => <button key={name} aria-pressed={kind === name}
        onClick={() => { set({ kind: name, rows: template, id: '' }); pick([0, 0]); }}>{kinds[name]}</button>)}
      {saved && <button onClick={() => { set(saved); pick([0, 0]); }}>保存済み</button>}
      <button onClick={() => { replace([[]], true); pick([0, 0]); }}>＋ 左上から作る</button>
    </div>
    <div className="scroll"><div className="plate preview" style={{ '--u': 100 / units(rows) + 'cqw' }}>
      {rows.map((row, r) => <div className="row" key={r}>{!row.length && <span>{r + 1} 段目 · 左から追加</span>}
        {row.map(([key, width, gap, step], col) => <button key={col} className={'cap ' + (step ? 'step' : '')} style={{ '--w': width, marginLeft: 'calc(2px + ' + gap + ' * var(--u))' }}
          onClick={() => pick([r, col])} aria-pressed={i === r && j === col}>{legend(key, kind)}</button>)}
      </div>)}
    </div></div>
    {current && <div className="line">
      <kbd>{current[0]}</kbd>
      <label>幅 <input type="number" step=".05" min=".4" max="10" value={+current[1].toFixed(3)} onChange={e => correct([current[0], +e.target.value, current[2], current[3]])}/></label>
      <label>左の間隔 <input type="number" step=".05" min="0" max="8" value={current[2]} onChange={e => correct([current[0], current[1], +e.target.value, current[3]])}/></label>
      {current[0] === 'Enter' && <button aria-pressed={current[3]} onClick={() => correct(['Enter', current[1], current[2], !current[3]])}>変形 Enter</button>}
      <button onClick={() => correct(null)}>この位置を削除</button>
    </div>}
    <div className="line">
      <button onClick={() => replace([...rows, []])} disabled={!rows.at(-1)?.length}>↵ 行末</button>
      <button onClick={() => add(['gap'])}>スキップ</button>
      <button onClick={() => { const next = structuredClone(rows); if (next.at(-1)?.length) next.at(-1)?.pop(); else if (next.length > 1) next.pop(); replace(next); pick([next.length - 1, (next.at(-1)?.length ?? 1) - 1]); }}>↶ 一つ戻す</button>
      <select aria-label="手動キー" value={manual} onChange={e => manualKey(e.target.value)}>
        {['Fn', ...names].map(k => <option key={k} value={k}>{k} · {k === 'Fn' ? '表示のみ' : words.key(k)}</option>)}
      </select>
      <button onClick={() => add([manual])}>＋ 手動追加</button>
    </div>
    <Register key={device} device={devices[device]} revision={revision} disabled={disabled} raised={raised} add={add} />
    <p className="hint">左上から一段ずつ登録し、行末で次の段へ。届かない Fn は手動で追加します。幅や空き、Enter の形は図を選んで調整します。</p>
    {notice && <p className="issues">{notice}</p>}
    <footer><button onClick={close}>閉じる</button><button className="main" disabled={device === -2 || inventory.corrupt} onClick={() => { void save(); }}>物理配列を保存</button></footer>
  </dialog>;
}

export function PhysicalPicker(props: Props) {
  const [inventory, set] = useState<Inventory | null>(null);
  const [open, show] = useState(false);
  const [issue, say] = useState('');
  const { choose } = props;
  useEffect(() => {
    let active = true;
    void post('/layouts').then(data => {
      if (active) { set(data); choose(restored(data)); }
    }, error => { if (active) say(problem(error).message); });
    return () => { active = false; };
  }, [choose]);
  function saved(p: Physical) {
    set(data => data && { ...data, saved: p, confirmed: !!p.id });
    choose({ ...p, id: '' });
  }
  async function inspect() {
    try {
      const data = await post('/layouts');
      say('');
      set(data);
      choose(restored(data));
      show(true);
    } catch (error) { say(problem(error).message); }
  }
  return <>
    <button onClick={() => { void inspect(); }}>
      ⌨ {kinds[props.physical.kind] ?? kinds.custom} ▾</button>
    {inventory && <small className="layout-status" role="status">{layoutStatus(inventory)}</small>}
    {issue && <small>{issue}</small>}
    {open && inventory && <Builder {...props} choose={saved} inventory={inventory} close={() => show(false)} />}
  </>;
}
