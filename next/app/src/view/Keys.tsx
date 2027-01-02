import { useState, type KeyboardEvent } from 'react';
import { adjacent, kana, legend, secondary, shifted, units, type Physical } from './geometry.ts';
import { Editor, type Editing } from './Editor.tsx';
import { pressed, type Block, type Modifier, type Rule } from '../model/keymap.ts';
import { mac, modifierLabel, front, initial, layerOf, output, placeText, switchKey, toggle, words, type Board, type Context, type Decision, type Loaded } from './model.ts';


const modifiers: Modifier[] = ['Shift', 'Ctrl', 'Alt', 'Meta'];

const directions = new Set(['Left', 'Right', 'Up', 'Down']);

interface Conditions {
  read: Loaded;
  board: Board;
  block: Block;
  context: Context;
  set: (context: Context) => void;
}

export function Layers({ read, board, block, context, set }: Conditions) {
  const conditions = block.rules.flatMap((r) => r.when);
  const apps = [...new Set(conditions.flatMap((t) => t.is === 'app' ? t.apps : []))];
  const devices = [...new Set(conditions.flatMap((t) => t.is === 'device' ? [t.device] : []))];
  if (apps.length) apps.push('other.exe');
  const languages = new Set(['ja', ...(conditions.some((t) => t.is === 'language') ? ['en'] : []), ...conditions.flatMap((t) => t.is === 'language' ? [t.language] : [])]);
  return <>
    <div className="layers" role="group" aria-label="層を選ぶ">
      <button aria-pressed={!board.layers.length} onClick={() => set({ ...context, layers: [] })}>基本</button>
      {read.layers.map((name) => {
        const by = switchKey(block.rules, name);
        const label = name === 'yoon' ? '拗音' : by ? words.chord(pressed(by)) : name;
        const help = by ? words.rule(read.map, by, by.action) : name;
        return <button key={name} title={help} data-layer={name} aria-pressed={board.layers.includes(name)}
          onClick={() => set({ ...context, layers: toggle(context.layers, name) })}>
          {label}{label !== name && <small>{name}</small>}
        </button>;
      })}
    </div>
    <div className="conditions">
      {read.blocks.length > 1 && <select aria-label="キーボードの設定" value={context.block}
        onChange={(e) => set({ ...initial, block: Number(e.target.value) })}>
        {read.blocks.map((b, i) => <option key={i} value={i}>{words.keyboards(b.match, true)}</option>)}
      </select>}
      <span>条件</span>
      {modifiers.map((mod) => <button key={mod} aria-pressed={context.held.includes(mod)}
        onClick={() => set({ ...context, held: toggle(context.held, mod) })}>{modifierLabel(mod)}</button>)}
      <button aria-pressed={context.ime} onClick={() => set({ ...context, ime: !context.ime })}>IME {context.ime ? 'オン' : 'オフ'}</button>
      {languages.size > 1 && <select aria-label="入力言語" value={context.language} onChange={(e) => set({ ...context, language: e.target.value })}>
        {[...languages].map((lang) => <option key={lang}>{lang}</option>)}
      </select>}
      {!!apps.length && <select aria-label="アプリの例" value={context.app ?? ''} onChange={(e) => set({ ...context, app: e.target.value || null })}>
        <option value="">アプリ不明</option>{apps.map((app) => <option key={app}>{app}</option>)}
      </select>}
      {!!devices.length && <select aria-label="機器名の例" value={context.device} onChange={(e) => set({ ...context, device: e.target.value })}>
        <option value="">機器名なし</option>{devices.map((d) => <option key={d}>{d}</option>)}
      </select>}
      <span className="hint">層は複数選べます。条件は画面上の試算用です。</span>
    </div>
  </>;
}

interface KeysProps {
  read: Loaded;
  block: Block;
  board: Board;
  selected: string;
  pick: (key: string) => void;
}

export function Keys({ read, block, board, selected, pick, physical, printed }: KeysProps & { physical: Physical; printed: boolean }) {
  const layout = physical.rows;
  const onBoard = new Set(layout.flat().map(c => c[0]));
  const [tab, setTab] = useState('Escape');
  const more = new Set(block.rules.flatMap(pressed).filter((k) => !onBoard.has(k)));
  const unreachable = !mac && more.delete('Zenkaku');
  function move(event: KeyboardEvent, key: string) {
    const direction = event.key.slice(5);
    if (!event.key.startsWith('Arrow') || !directions.has(direction)) return;
    event.preventDefault();
    const to = adjacent(layout, key, direction) ?? key;
    document.getElementById(`key-${to}`)?.focus();
    setTab(to);
  }
  return <>
    <div className="scroll"><div className="plate"><div id="board" role="group" aria-label="物理配列" style={{ '--u': 100 / units(layout) + 'cqw' }}>
      {layout.map((row, i) => <div className="row" key={i}>
        {row.map(([key, width, gap, stepped], j) => {
          const dim = { '--w': width, marginLeft: 'calc(2px + ' + gap + ' * var(--u))' };
          if (key === 'gap') return <span key={j} className="gap" style={{ '--w': width + gap }} />;
          if (key === 'Fn') return <span key={j} className="cap same fn" style={dim} title="本体の機能 · 入力を推測しません">Fn</span>;
          const print = legend(key, physical.kind);
          const index = board.keys[key]?.rule;
          const assigned = index == null ? undefined : block.rules[index];
          const rule = printed ? undefined : assigned;
          const main = rule ? output(rule.action, true) : print;
          const face = front(rule);
          const style = [stepped && 'step', rule ? 'mapped' : 'same', main.length > 4 && 'long', main.length > 6 && 'longer',
            selected === key && 'selected', board.layers.includes(layerOf(rule?.action) ?? '') && 'owner'].filter(Boolean).join(' ');
          const help = assigned ? words.rule(read.map, assigned, assigned.action) : words.spokenKey(key) + ' はそのまま';
          return <button key={key} id={`key-${key}`} data-key={key} style={dim} title={help} aria-label={help}
            className={`cap ${style}`} aria-pressed={selected === key} tabIndex={(onBoard.has(tab) ? tab : layout.flat().find(c => c[0] !== 'gap' && c[0] !== 'Fn')?.[0]) === key ? 0 : -1}
            onKeyDown={(e) => move(e, key)} onClick={() => { pick(key); setTab(key); }}>
            {rule && <span className="was">{print}</span>}<span className="legend">{main}</span>
            {printed && physical.kind === 'compact' && shifted[key] && <span className="shifted">{shifted[key]}</span>}
            {printed && physical.kind === 'compact' && kana.has(key) && <span className="kana">{kana.get(key)}</span>}
            {printed && physical.kind === 'compact' && secondary[key] && <span className="sub">{secondary[key]}</span>}
            {face && <span className="front">{face}</span>}
          </button>;
        })}
      </div>)}
    </div></div></div>
    <div className="hint legend-note">{printed ? '刻印を表示中です。キーを選ぶと現在の割り当てを確認できます。' : '小さい字は刻印、大きい字は出力、下の帯は併用時などの働きです。' + (mac ? '⌃ は Control、⇧ は Shift、⌥ は Option、⌘ は Command を表します。' : '⌃ は Ctrl、⇧ は Shift、⊞ は Win を表します。')}</div>
    {unreachable && <p className="issues">Windows の半角／全角は Grave として届きます。入力に Zenkaku を指定した行は使えません。入力側を Grave に変更してください。</p>}
    {!!more.size && <div className="extra">図にないキー {[...more].map((k) => {
      const id = board.keys[k]?.rule;
      const rule = id == null ? undefined : block.rules[id];
      return <button aria-pressed={selected === k} key={k} onClick={() => pick(k)}>{words.key(k)}{rule && ' → ' + output(rule.action)}</button>;
    })}</div>}
  </>;
}

interface ReasonProps extends Omit<KeysProps, 'pick'>, Editing { decision: Decision | null; index: number }

const outcomes: Record<string, string> = {
  waiting: '判定待ち', tap: '短押し', hold: '長押し', nothing: '出力なし', chord: '同時押し', latched: '次のキーを待機', expired: '時間切れ',
};

export function Reason({ read, block, board, selected, decision, index, ...editing }: ReasonProps) {
  const choice = decision ? decision.choice : board.keys[selected];
  const id = decision ? decision.rule : choice?.rule;
  const rule = id == null ? undefined : block.rules[id];
  const line = (i: number) => placeText(read.blocks[index]?.rules[i]?.place);
  const text = (r: Rule) => words.rule(read.map, r, r.action);
  const others = choice?.candidates.filter((c) => c.rule !== id)
    .sort((a, b) => Number(a.failed !== null) - Number(b.failed !== null)) ?? [];
  const chords = block.rules.map((r, i) => ({ r, i })).filter(({ r, i }) => r.with.length && !pressed(r).includes('Zenkaku') && pressed(r).includes(selected) && i !== id);
  const active = new Set(decision?.active_chords ?? board.active_chords);
  function condition(r: Rule) {
    if (!r.when.length) return '基本';
    const positive = r.when.filter(t => !('on' in t) || t.on);
    if (positive.length && positive.length < r.when.length) {
      return positive.map(t => t.is === 'layer' && t.layer === 'yoon' ? '拗音' : t.is === 'ime' ? 'IME オン' : words.phrase(read.map, [t])).join(' ＋ ') + '（他の条件は詳細）';
    }
    return r.when.map(t => {
      if (t.is !== 'layer') return words.phrase(read.map, [t]);
      const by = switchKey(block.rules, t.layer);
      if (by && by.action.do !== 'toggle') return words.chord(pressed(by)) + (t.on ? ' を押しているとき' : ' を離しているとき');
      return (t.layer === 'yoon' ? '拗音' : t.layer) + (t.on ? ' オン' : ' オフ');
    }).join(' · ');
  }
  function chordStatus(i: number) {
    if (!active.has(i)) return condition(block.rules[i]!);
    const group = board.chords.find((ids) => ids.includes(i));
    return group && group.find((n) => active.has(n)) !== i ? '優先順位で負けた行' : '同時に押すと採用';
  }
  const nine = board.keys.Num9?.rule;
  const prefix = nine == null ? null : block.rules[nine]?.action;
  const action = rule?.action;
  const tap = action?.do === 'tap_hold' ? action : null;
  const holding = tap && decision?.outcome === 'hold';
  const expected = holding ? ('key' in tap.hold ? [tap.hold.key] : []) :
    tap ? tap.tap : action && 'keys' in action ? action.keys : action?.do === 'once' ? [action.modifier] : [selected];
  // A call can also finish an earlier press, even when the chosen action
  // is a layer switch that emits nothing.
  const combined = decision?.sent.length && expected.join('+') !== decision.sent.join('+')
    ? decision.sent.map(words.key).join(' → ') : null;
  const outcome = decision?.outcome ? outcomes[decision.outcome] : null;
  const result = decision?.outcome === 'expired' ? '出力なし' : rule ? output(rule.action) : words.key(selected);
  const held = rule?.action.do === 'tap_hold' && decision?.outcome === 'hold' ? front(rule) : null;
  return <aside className="reason" aria-label="このキーの決まり">
    <div className="chosen">
      <span className="eyebrow">{outcome ?? (rule?.when.length ? condition(rule) : rule ? '採用した決まり' : '刻印どおり')}</span>
      <h2><kbd>{words.key(selected)}</kbd> → {held ?? (decision?.outcome === 'waiting' ? '…' : result)}</h2>
      {rule && !decision && <Diagram rule={rule} />}
      {selected === 'G' && action?.do === 'type' && action.keys.join() === 'Y,U' && prefix?.do === 'keys' && prefix.keys.join() === 'K' &&
        <p className="example"><kbd>9</kbd> → <kbd>G</kbd> 出力 <strong>k → y → u</strong></p>}
      <Editor key={selected + '/' + index + '/' + id} {...editing} {...{ read, selected, block, rule }} />
      {rule ? <details><summary>詳細・設定行</summary>
        {id != null && <strong className="where">{line(id)}</strong>}<p>{text(rule)}</p>
      </details> : <p>{decision?.outcome === 'waiting' ? 'ほかのキーか、指を離すのを待っています。' : 'この条件では置き換えません。'}</p>}
      {combined && <p className="hint">今回の判定で出たキー {combined}</p>}

    </div>
    {!!others.length && <section><h3>同じキーのほかの決まり</h3>
      {others.map((item) => {
        const r = block.rules[item.rule];
        if (!r) return null;
        const same = item.failed === null;

        const fallback = same && !!rule && r.when.length < rule.when.length &&
          r.when.every(t => rule.when.some(v => JSON.stringify(t) === JSON.stringify(v)));
        const reason = fallback ? condition(r) + 'の割り当て' : same ? (decision && (rule?.with.length || id !== choice?.rule) ? '今回の判定では未採用' : '条件が重複 · 優先順で未採用') : condition(r);
        return <div className="other" key={item.rule}><b className={fallback ? 'fallback' : same ? 'lost' : ''}>{reason}</b>
          <Diagram rule={r} />
          <details><summary>詳細・設定行</summary><div className="where">{line(item.rule)}</div><p>{text(r)}</p></details></div>;
      })}
    </section>}
    {!!chords.length && <section><h3>同時押し · {block.chord_within} ミリ秒以内</h3>
      {chords.map(({ r, i }) => <div className="other" key={i}>
          <b className={chordStatus(i) === '優先順位で負けた行' ? 'lost' : ''}>{chordStatus(i)}</b>
          <Diagram rule={r} /><details><summary>詳細・設定行</summary><div className="where">{line(i)}</div>{text(r)}</details></div>)}
    </section>}
    {!others.length && !chords.length && <p className="hint">ほかに重なる決まりはありません。</p>}
  </aside>;
}

function Diagram({ rule }: { rule: Rule }) {
  const a = rule.action;
  function caps(keys: string[], join = '+') {
    return keys.length ? keys.map((k, i) => <span key={i}>{i > 0 && ' ' + join + ' '}<kbd>{words.key(k)}</kbd></span>) : 'なし';
  }
  return <div className="diagram">
    <div>{caps(pressed(rule))} <small>{a.do === 'tap_hold' ? '単押し' : a.do === 'once' ? '次の一打' : ''} → </small>
      {a.do === 'tap_hold' ? caps(a.tap) : 'keys' in a ? caps(a.keys, a.do === 'type' ? '→' : '+') : <kbd>{output(a)}</kbd>}</div>
    {a.do === 'tap_hold' && <div>{caps(pressed(rule))} <small>{a.typing === 'at_once' ? '＋ 他キー' : '長押しなど'} → </small>
      <kbd>{'layer' in a.hold ? a.hold.layer : words.key(a.hold.key)}</kbd></div>}
  </div>;
}
