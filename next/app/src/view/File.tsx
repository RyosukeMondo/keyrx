import { useMemo } from 'react';
import type { HostProblem } from '../backend/wire.ts';
import { addressId, addressIn, pressed, sameAction, type Rule } from '../model/keymap.ts';
import { decode, initial, picture, placeText, words, type Fault, type Loaded, type Reading, type State } from './model.ts';

function Issues({ title, items }: { title: string; items: HostProblem[] }) {
  return items.length ? <div className="issues" role="status"><h3>{title} · {items.length} 件</h3>
    {items.map(({ place, message }, i) => <p key={i}>
      {place && <strong>{placeText(place)} </strong>}{words.mistake(message) ?? message}
    </p>)}
  </div> : null;
}

export function ErrorNote({ fault }: { fault: Fault }) {
  const errors = fault.problems ?? [];
  if (errors.length) return <Issues title="ファイルの誤り" items={errors} />;
  return <p role="alert" className="issues">{words.mistake(fault.message) ?? fault.message}</p>;
}

function entries(doc: Loaded) {
  const rows = new Map<string, { rule: Rule; where: string; pattern: string }>();
  doc.map.keyboards.forEach((block, index) => {
    block.rules.forEach((rule, i) => {
      const where = placeText(doc.blocks[index]?.rules[i]?.place);
      rows.set(addressId(addressIn(block.match, rule)), { rule, where, pattern: block.match });
    });
  });
  return rows;
}

// A move can change the winner without changing either rule. Compare the
// engine's candidate order, which also accounts for more specific conditions.
function priority(doc: Loaded, other: ReturnType<typeof entries>) {
  const groups = new Map<string, { label: string; ids: string[]; lines: string[] }>();
  doc.map.keyboards.forEach((block, index) => {
    const { keys, chords } = picture(doc, { ...initial, block: index });
    const orders = Object.values(keys).map((v) => v.candidates.map((c) => c.rule));
    for (const candidates of [...orders, ...chords]) {
      if (candidates.length < 2) continue;
      const first = block.rules[candidates[0] ?? -1];
      if (!first) continue;
      const name = pressed(first);
      const label = (block.match === '*' ? '' : block.match + ' · ') + words.chord(name);
      const ids: string[] = [];
      const lines: string[] = [];
      for (const rule of candidates) {
        const r = block.rules[rule];
        if (!r) continue;
        const id = addressId(addressIn(block.match, r));
        if (!other.has(id)) continue;
        ids.push(id);
        lines.push(placeText(doc.blocks[index]?.rules[rule]?.place) + ' ' + words.rule(doc.map, r, r.action));
      }
      groups.set(JSON.stringify([block.match, [...name].sort()]), { label, ids, lines });
    }
  });
  return groups;
}

function compare(before: Reading, after: Reading) {
  const a = decode(before);
  const b = decode(after);
  const old = entries(a);
  const fresh = entries(b);
  const ids = new Set([...old.keys(), ...fresh.keys()]);
  const result: { label: string; before: string; after: string }[] = [];
  for (const id of ids) {
    const prev = old.get(id);
    const next = fresh.get(id);
    if (sameAction(prev?.rule.action ?? null, next?.rule.action ?? null)) continue;
    const example = next ?? prev;
    if (!example) continue;
    const where = example.where;
    const keys = words.chord(pressed(example.rule));
    const pattern = example.pattern === '*' ? '' : example.pattern + ' · ';
    result.push({
      label: `${pattern}${keys} · ${where}`,
      before: prev ? words.rule(a.map, prev.rule, prev.rule.action) : 'この決まりはありません',
      after: next ? words.rule(b.map, next.rule, next.rule.action) : 'この決まりはありません',
    });
  }
  const options = (doc: Loaded) => doc.map.keyboards.map((block) => {
    const hands = block.hands.map((h) => words.key(h.key) + ' ' + h.hand).join('、');
    return [block.match, '同時押し ' + block.chord_within + ' ms', block.exact_modifiers ? '修飾キーを限定' : '修飾キーを引き継ぐ', hands].filter(Boolean).join(' · ');
  }).join(' / ');
  if (options(a) !== options(b)) result.push({ label: 'キーボードごとの条件・順番', before: options(a), after: options(b) });
  const common = (rows: typeof old) => [...rows.keys()].filter((id) => old.has(id) && fresh.has(id)).join('\n');
  if (common(old) !== common(fresh)) {
    const groups = priority(b, old);
    for (const [name, prev] of priority(a, fresh)) {
      const next = groups.get(name);
      if (!next) continue;
      const moved = prev.ids.map((id, i) => id !== next.ids[i]);
      if (!moved.includes(true)) continue;
      const order = (lines: string[]) => lines.filter((_, i) => moved[i]).join(' → ');
      result.push({ label: prev.label + ' · 優先順', before: order(prev.lines), after: order(next.lines) });
    }
  }
  return result;
}

function Difference({ before, after, pending }: { before: Reading; after: Reading; pending: boolean }) {
  const rows = useMemo(() => compare(before, after), [before, after]);
  const same = before.fingerprint === after.fingerprint;
  return <div className="difference">
    <h3>{pending ? '保存した変更 · 未反映' : '読み込み直した変更 · 反映済み'}{rows.length ? ' ' + rows.length + ' 件' : ''}</h3>
    <p>{pending ? 'キーの絵は現在使用中の設定です。「読み込み直す」で変更を反映できます。' : 'キーの絵は新しい設定に切り替わりました。'}</p>
    {rows.length ? <table><thead><tr><th>キーと行</th><th>{pending ? '使用中' : '変更前'}</th><th>{pending ? '保存したファイル' : '変更後'}</th></tr></thead>
      <tbody>{rows.map((r, i) => <tr key={i}><th>{r.label}</th><td>{r.before}</td><td>{r.after}</td></tr>)}</tbody>
    </table> : <p>{same ? '行の位置または注意だけが変わりました。' : '決まりの並びや設定の版が変わりました。'}</p>}
  </div>;
}

export function File({ state: s, previous }: { state: State; previous: Reading | null }) {
  const { live, disk, problem } = s;
  const changed = disk && live && (live.fingerprint !== disk.fingerprint || live.from_backup ||
    JSON.stringify(live.blocks) !== JSON.stringify(disk.blocks) || JSON.stringify(live.notes) !== JSON.stringify(disk.notes));
  return <section className="files" aria-label="読み込みの詳細">
    {problem && <><ErrorNote fault={problem} />{live && <p>前回の設定で動作を続けています。</p>}</>}
    {live?.from_backup && <p className="issues">前回の控えを使用中です。元の行番号は控えに残っていません。控えの場所 {live.path}</p>}
    {live && <Issues title="読み込み時の注意" items={live.notes} />}
    {disk && (!live || changed) && <Issues title="保存したファイルの注意" items={disk.notes} />}
    {changed && live && disk ? <Difference before={live} after={disk} pending /> :
      previous && live && !problem ? <Difference before={previous} after={live} pending={false} /> :
        !problem && live && disk && <p className="match">使用中の設定と保存したファイルの割り当ては一致しています。</p>}
  </section>;
}
