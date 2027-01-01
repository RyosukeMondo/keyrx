// A snapshot has no store, keyboard listener, file writer or service connection.
import { useState } from 'react';
import { addressId, blockOf, countRules, isChord, pressed, ruleAt, viewOf, viewsOf, type Block, type Keymap, type Rule, type Term } from '../model/keymap.ts';
import type { Words } from '../words/words.ts';
import { Picture } from './Picture.tsx';
import './layout-view.css';

interface Props {
  words: Words;
  name: string;
  keymap: Keymap;
  initialMatch?: string;
  controls?: ((key: string, when: Term[], rule: Rule | undefined) => React.ReactNode) | undefined;
}

export function LayoutView({ words, name, keymap, initialMatch, controls }: Props) {
  const { t } = words;
  const [match, choose] = useState(initialMatch ?? '');
  const block = blockOf(keymap, match) ?? keymap.keyboards[0];
  if (!block) return <p>{t.inspect.unavailable}</p>;
  return (
    <section className="layout-view">
      <div className="line">
        <strong>{name}</strong>
        <span className="tag">{t.inspect.count(countRules(keymap))}</span>
        {keymap.keyboards.length > 1 &&
          <select aria-label={t.top.keyboard} value={block.match} onChange={(e) => choose(e.target.value)}>
            {keymap.keyboards.map((b) => <option key={b.match} value={b.match}>{words.keyboards(b.match, true)}</option>)}
          </select>}
        {keymap.keyboards.length === 1 && <span>{words.keyboards(block.match, false)}</span>}
      </div>
      <Conditions key={block.match} words={words} block={block} keymap={keymap} controls={controls} />
    </section>
  );
}

// Show conditions as written. Applying overlapping conditions is the engine's job.
function Conditions({ words, block, keymap, controls }: { words: Words; block: Block; keymap: Keymap; controls: Props['controls'] }) {
  const { match, rules } = block;
  const { t } = words;
  const [view, look] = useState('');
  const [key, pick] = useState<string | null>(null);
  const used = new Set(rules.map((rule) => viewOf(rule.when)));
  const views = viewsOf(keymap, match).filter((terms) => !terms.length || used.has(viewOf(terms)));
  const when = views.find((terms) => viewOf(terms) === view) ?? [];
  const label = (terms: Term[]) => terms.length ? words.phrase(keymap, terms) : t.view.usualTab;
  const here = rules.filter((r) => viewOf(r.when) === view);
  const rows = key === null ? here : rules.filter((r) => pressed(r).includes(key));
  const say = (rule: Rule) => words.rule(keymap, { ...rule, when: [] }, rule.action);
  const usual = (rule: Rule) => {
    const base = ruleAt(keymap, { ...rule, match, when: [] });
    if (base) return say(base);
    return isChord(rule) ? '—' : words.rule(keymap, { ...rule, when: [] }, null);
  };
  return (
    <>
      <div className="line">
        <label>{t.view.label}
          <select value={view} onChange={(e) => { look(e.target.value); pick(null); }}>
            {views.map((terms) => <option key={viewOf(terms)} value={viewOf(terms)}>{label(terms)}</option>)}
          </select>
        </label>
        <span className="hint">{t.inspect.help}</span>
      </div>
      <Picture id="snapshot" words={words} keymap={keymap} match={match} when={when}
        selected={key === null ? [] : [key]} onPick={(_, k) => pick(k === key ? null : k)} />
      {key !== null && controls?.(key, when, ruleAt(keymap, { match, key, when, with: [] }))}
      {key !== null && (
        <div className="line">
          <h3>{t.inspect.compare(words.key(key))}</h3>
          <button type="button" className="link" onClick={() => pick(null)}>{t.inspect.all}</button>
        </div>
      )}
      {key !== null && !rows.length && <p>{words.rule(keymap, { key, when: [], with: [] }, null)}</p>}
      <table>
        <caption>{key === null ? label(when) : words.key(key)} · {t.inspect.count(rows.length)}</caption>
        <thead><tr>
          <th scope="col">{key === null ? t.inspect.key : t.view.label}</th>
          {key === null && view && <th scope="col">{t.view.usualTab}</th>}
          <th scope="col">{t.inspect.assignment}</th>
        </tr></thead>
        <tbody>{rows.map((rule) => (
          <tr key={addressId({ ...rule, match })}>
            <th scope="row">{key === null ? words.chord(pressed(rule)) : label(rule.when)}</th>
            {key === null && view && <td>{usual(rule)}</td>}
            <td>{say(rule)}</td>
          </tr>
        ))}</tbody>
      </table>
    </>
  );
}
