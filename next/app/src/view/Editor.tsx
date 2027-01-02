import { Commit, Difference, Modifiers } from './Review.tsx';
import { useEffect, useRef, useState } from 'react';
import { changes, key_names } from '../engine/keyrx_web.js';
import { addressIn, pressed, ruleAt, withRule, type Action, type Block, type Rule, type Term, type Typing } from '../model/keymap.ts';
import { MODIFIERS } from '../model/keys.ts';
import { ask, nextAttempt, post, problem, type Draft } from './api.ts';
import { modifierLabel, output, words, type Context, type Loaded } from './model.ts';
import { system, windows } from './system.ts';

export interface Editing {
  revision: number;
  raised: boolean;
  disabled: boolean;
  context: Context;
  reload: (message: string) => void;
}
interface Props extends Editing {
  read: Loaded;
  block: Block;
  selected: string;
  rule: Rule | undefined;
}
type Edit = 'new' | 'change' | 'restore' | 'swap';
const modes: Record<Action['do'], string> = {
  keys: '→ キー', tap_hold: '◉ 単押し・併用', layer: '▤ 押す間', toggle: '⇄ 層切替',
  once: '① 次の一打', type: '⇢ 順番', unshifted: '−⇧ Shift 解除',
};
const usual = (key: string): Record<Action['do'], Action> => ({
  keys: { do: 'keys', keys: [key] }, type: { do: 'type', keys: [key] }, unshifted: { do: 'unshifted', keys: [key] },
  layer: { do: 'layer', layer: 'mod0' }, toggle: { do: 'toggle', layer: 'mod0' },
  tap_hold: { do: 'tap_hold', tap: [key], hold: { layer: 'mod0' }, after: null, typing: 'at_once', pause: 0 },
  once: { do: 'once', modifier: 'LShift', within: 1000, after: 200 },
});
function KeySelect({ name, value, set, keys }: { name: string; value: string; set: (key: string) => void; keys?: string[] }) {
  return <select aria-label={name} value={value} onChange={e => set(e.target.value)}>
    {(keys ?? JSON.parse(key_names()) as string[]).map(k => <option key={k} value={k}>{words.key(k)} · {k}</option>)}
  </select>;
}
function Targets({ keys, set, sequence }: { keys: string[]; set: (keys: string[]) => void; sequence: boolean }) {
  return <>
    <div className="line"><strong>出力</strong>
      {keys.map((key, i) => <span className="line" key={i}>
        {i > 0 && (sequence ? '→' : '＋')}
        <KeySelect name={'出力 ' + (i + 1)} value={key} set={v => set(keys.map((k, n) => i === n ? v : k))} />
        <button aria-label={'出力を外す ' + (i + 1)} onClick={() => set(keys.filter((_, n) => n !== i))}>×</button>
      </span>)}
      <button onClick={() => set([...keys, 'A'])}>＋</button>
    </div>
    <div className="line">
      {!sequence && <Modifiers keys={keys} set={set} />}
      {['Enter', 'Backspace', 'Tab', 'Space', 'Escape', 'Equal', 'Left', 'Down', 'Up', 'Right'].map(k =>
        <button key={k} onClick={() => set(sequence ? [...keys, k] : [...keys.filter(key => MODIFIERS.includes(key)), k])}>{output({ do: 'keys', keys: [k] }, true)}</button>)}
    </div>
  </>;
}
function Behavior({ a, change }: { a: Action; change: (action: Action) => void }) {
  function layer(value: string, set: (s: string) => void) {
    return <label>層 <input list="layer-list" value={value} onChange={e => set(e.target.value)} /></label>;
  }
  function time(label: string, n: number, set: (v: number) => void) {
    return <label>{label} <input type="number" min="0" value={n} onChange={e => set(+e.target.value)} /> ms</label>;
  }
  if ('layer' in a) return layer(a.layer, v => change({ ...a, layer: v }));
  if (a.do === 'once') return <div className="line">
    <strong>Single shot</strong>
    <KeySelect keys={MODIFIERS} value={a.modifier} name="修飾キー" set={modifier => change({ ...a, modifier })} />
    {time('待ち時間', a.within, within => change({ ...a, within }))}
    {time('長押し', a.after, after => change({ ...a, after }))}
  </div>;
  if ('keys' in a) return <Targets sequence={a.do === 'type'} keys={a.keys} set={keys => change({ ...a, keys })} />;
  return <>
    <Targets sequence={false} keys={a.tap} set={tap => change({ ...a, tap })} />
    <div className="line"><strong>併用時</strong>
      <button aria-pressed={'layer' in a.hold} onClick={() => change({ ...a, hold: { layer: 'mod0' } })}>▤ 層</button>
      <button aria-pressed={'key' in a.hold} onClick={() => change({ ...a, hold: { key: 'LCtrl' } })}>⌃ 修飾・キー</button>
      {'layer' in a.hold ? layer(a.hold.layer, v => change({ ...a, hold: { layer: v } })) :
        <KeySelect name="併用キー" value={a.hold.key} set={key => change({ ...a, hold: { key } })} />}
    </div>
    <div className="line"><label>他キーで判定 <select value={a.typing} onChange={e => change({ ...a, typing: e.target.value as Typing })}>
      <option value="at_once">すぐに</option><option value="decides">離す順で</option><option value="other_hand">反対の手で</option><option value="ignored">判定しない</option>
    </select></label>
    <label className="check"><input type="checkbox" checked={a.after !== null} onChange={e => change({ ...a, after: e.target.checked ? 200 : null })}/>長押しでも判定</label>
    {a.after != null && time('長押し', a.after, after => change({ ...a, after }))}
    {time('連打猶予', a.pause, pause => change({ ...a, pause }))}</div>
  </>;
}

function Details({ draft }: { draft: Draft }) {
  return <>
    <Difference before={draft.before} after={draft.after} />
    {!!draft.notes.length && <details><summary>設定上の注意 {draft.notes.length} 件</summary>
      {draft.notes.map((n, index) => <p key={index}>{n.line} 行目 {words.mistake(n.message) ?? n.message}</p>)}</details>}
    <small>バックアップ {draft.backup}</small>
  </>;
}

function receipt(saved: { applied?: boolean; apply_error?: { message: string; reason?: { kind: string } } }, restore: boolean) {
  const action = restore ? '復元' : '保存';
  if (saved.applied) return action + 'して反映しました。';
  if (saved.apply_error?.reason?.kind === 'cannot_keep') return '反映済み · 次回起動用の控えを保存できませんでした。';
  return action + 'しました。反映を確認できません。' + (saved.apply_error?.message ?? '');
}

function EditDialog({ read, block, selected, rule, context, revision, raised, close, mode }: Props & { mode: Edit; close: (message?: string) => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const active = useRef(0);
  const [draft, show] = useState<Draft | null>(null);
  const [busy, wait] = useState(false);
  const [error, say] = useState('');
  const before = mode === 'change' ? rule : undefined;
  const [action, change] = useState<Action>(before?.action ?? usual(selected).keys);
  const [when, set] = useState<Term[]>(before?.when ?? context.layers.map(layer => ({ is: 'layer', layer, on: true })));
  const [others, chord] = useState(before?.with ?? []);
  const key = before?.key ?? selected;
  const swap = mode === 'swap';
  const [otherKey, partner] = useState(selected === 'A' ? 'B' : 'A');
  const restore = mode === 'restore';
  const [generation, selectGeneration] = useState('restore');
  const at = { key, with: others, match: block.match, when };
  const partnerAt = { ...at, key: otherKey };
  const left = ruleAt(read.map, at)?.action;
  const right = ruleAt(read.map, partnerAt)?.action;
  const conflict = !before && !swap && ruleAt(read.map, at);
  function clear() {
    const id = active.current;
    active.current = 0;
    if (id) void post('/end', id).catch(() => {});
  }
  useEffect(() => { dialog.current?.showModal(); return clear; }, []);
  async function preview(remove = false) {
    clear();
    const id = nextAttempt();
    active.current = id;
    wait(true);
    say('');
    try {
      // Exchange two physical positions under the same conditions. Keep
      // tap/hold, shortcuts and complete sequences together with their key.
      const next = swap ? withRule(withRule(read.map, at, right ?? usual(otherKey).keys), partnerAt, left ?? usual(key).keys) :
        withRule(read.map, before ? addressIn(block.match, before) : at, remove ? null : action);
      const list: unknown = restore ? generation : JSON.parse(changes(JSON.stringify(read.map), JSON.stringify(next)));
      const checked = await post('/draft', id, revision, list);
      if (active.current === id) show(checked);
    } catch (e) {
      say(typeof e === 'string' ? e : problem(e).message);
    } finally { wait(false); }
  }
  async function save() {
    wait(true);
    const id = active.current;
    try {
      const saved = await ask('/save', id, revision, () => active.current === id, draft?.ticket);
      if (saved && active.current === id) close(receipt(saved, restore));
    } catch (e) { say(problem(e).message); show(null); }
    finally { wait(false); }
  }
  function condition(t: Term, label: string) {
    const same = (other: Term) => JSON.stringify(other) === JSON.stringify(t);
    const on = when.some(same);
    return <button key={label} aria-pressed={on} onClick={() => set(on ? when.filter(v => !same(v)) : [...when, t])}>{label}</button>;
  }
  return <dialog className="studio" ref={dialog} aria-label="割り当ての編集" onCancel={() => close()}>
    <h2>{restore ? '↶ バックアップから復元' : swap ? <><kbd>{words.key(key)}</kbd> ⇄ <kbd>{words.key(otherKey)}</kbd> 配列を入れ替え</> : <><kbd>{words.chord(before ? pressed(before) : [key, ...others])}</kbd> → {output(action)} <small>{before ? '編集' : '新規割り当て'}</small></>}</h2>
    {swap && !draft && <fieldset disabled={busy}>
      <div className="line"><strong>相手のキー</strong><KeySelect name="入れ替えるキー" value={otherKey} set={partner} /></div>
      <p>基本の割り当てを併用時の働きごと交換します。層やアプリごとの決まりは残ります。</p>
      <p><kbd>{words.key(key)}</kbd> → {output(right ?? usual(otherKey).keys)}  <kbd>{words.key(otherKey)}</kbd> → {output(left ?? usual(key).keys)}</p>
    </fieldset>}
    {!swap && !restore && !draft && <fieldset disabled={busy}>
      <datalist id="layer-list">{read.layers.map(layer => <option key={layer}>{layer}</option>)}</datalist>
      {before ? <div className="hint">条件 {when.length ? words.phrase(read.map, when) : '基本'} · 変更前 {output(before.action)}</div> :
        <>
          <div className="line"><strong>条件</strong><button aria-pressed={!when.length} onClick={() => set([])}>基本</button>
            {read.layers.map(layer => condition({ is: 'layer', layer, on: true }, layer))}
            {condition({ is: 'ime', on: true }, 'IME オン')}
            {(['Shift', 'Ctrl', 'Alt', 'Meta'] as const).map(modifier => condition({ is: 'held', modifier, on: true }, system === windows ? modifier : modifierLabel(modifier)))}
          </div>
          <div className="line"><button onClick={() => chord(others.length ? [] : [key === 'J' ? 'K' : 'J'])} aria-pressed={!!others.length}>＋ 同時押し</button>
            {others[0] && <KeySelect name="同時に押すキー" value={others[0]} set={v => chord([v])} />}</div>
        </>}
      <div className="line actions">{(Object.keys(modes) as Action['do'][]).map(k =>
        <button key={k} aria-pressed={action.do === k} onClick={() => change(before?.action.do === k ? before.action : usual(key)[k])}>{modes[k]}</button>)}</div>
      <Behavior a={action} change={change} />
      {conflict && <p className="issues">同じ条件に {output(conflict.action)} が割り当て済みです。別の条件を選ぶか、元の決まりを編集してください。</p>}
    </fieldset>}
    {restore && !draft && <label>現在のファイルと比較する控え
      <select disabled={busy} value={generation} onChange={e => selectGeneration(e.target.value)}>
        <option value="restore">直前の内容</option>
        {[2, 3, 4, 5].map(n => <option key={n} value={'restore:' + n}>{n}世代前</option>)}
      </select>
    </label>}
    {draft && <><Details draft={draft} /><p>確定すると、すぐに使用中の配列に反映します。</p></>}
    {error && <p className="issues" role="alert">{error}</p>}
    {busy && <p role="status">{draft && raised ? '保存の確認待ち · タスクバーの K で許可または拒否してください。' : '確認中…'}</p>}
    <footer>
      {before && !draft && <button disabled={busy} onClick={() => { void preview(true); }}>割り当てを外す</button>}
      <button onClick={() => close()}>{busy ? '確認を取り消す' : '閉じる'}</button>
      {draft ? <Commit restore={restore} busy={busy} back={() => { clear(); show(null); }} save={() => { void save(); }} />
        : <button className="main" disabled={busy || !!conflict && !restore || swap && otherKey === selected} onClick={() => { void preview(); }}>差分を確認</button>}
    </footer>
  </dialog>;
}
export function Editor(props: Props) {
  const [mode, edit] = useState<Edit | null>(null);
  const [undo, setUndo] = useState('');
  const [pending, wait] = useState(false);
  const active = useRef(0);
  useEffect(() => () => {
    if (active.current) void post('/end', active.current).catch(() => {});
    active.current = 0;
  }, []);
  const start = (m: Edit) => { setUndo(''); edit(m); };
  async function previous() {
    if (active.current) return;
    const id = nextAttempt();
    active.current = id;
    wait(true);
    setUndo('');
    try {
      const checked = await post('/draft', id, props.revision, 'restore');
      const saved = await ask('/save', id, props.revision, () => active.current === id, checked.ticket);
      if (saved && active.current === id) props.reload(receipt(saved, true));
    } catch (e) { setUndo(problem(e).message); }
    finally {
      active.current = 0;
      wait(false);
      void post('/end', id).catch(() => {});
    }
  }
  return <>
    <div className="line tools">
      {props.rule && <button className="main" disabled={props.disabled || pending} onClick={() => start('change')}>✎ 編集</button>}
      <button disabled={props.disabled || pending} onClick={() => start('new')}>＋ 新規</button>
      <button disabled={props.disabled || pending} onClick={() => start('swap')} title="基本の割り当てを交換">⇄ 交換</button>
      <button disabled={props.disabled || pending} onClick={() => start('restore')}>↶ 復元</button>
      <button disabled={props.disabled || pending} onClick={event => { if (event.isTrusted) void previous(); }}>ひとつ前に戻す</button>
    </div>
    {pending && <p role="status">復元中…{props.raised && ' 確認が出た場合は K で回答してください。'}</p>}
    {undo && <p role="alert">{undo}</p>}
    {mode && <EditDialog {...props} context={mode === 'swap' ? { ...props.context, layers: [] } : props.context} mode={mode} close={saved => { edit(null); if (saved) props.reload(saved); }} />}
  </>;
}
