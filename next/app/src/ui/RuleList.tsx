// Every rule of this keyboard in words. A sentence leads to its key.
import { useState } from 'react';
import { addressId, countRules, viewOf, viewsOf, blockOf, numbered, type Address, type Rule } from '../model/keymap.ts';
import { docOf, draftOf, isScript } from '../store/state.ts';
import { sentence } from '../words/sentence.ts';
import { useApp, useStore, useWords } from './context.ts';
import { focusOn } from './focus.ts';
import { ScriptBand } from './ScriptBand.tsx';
import { Sentence } from './Sentence.tsx';

/** Fewer rules than this are seen at a glance. */
const WORTH_SEARCHING = 9;

export function RuleList() {
  const s = useApp();
  const store = useStore();
  const words = useWords();
  const { t } = words;
  const [wanted, setWanted] = useState('');
  const keymap = draftOf(s);
  const doc = docOf(s);
  const rules = blockOf(keymap, s.match)?.rules ?? [];
  const count = countRules(keymap);
  const places = new Map(numbered(doc?.loaded.keymap ?? keymap).map((at, i) => [addressId(at), doc?.loaded.places[i]]));
  const text = wanted.trim().toLowerCase();
  const fits = (rule: Rule) => !text || words.rule(keymap, rule, rule.action).toLowerCase().includes(text);
  const groups = viewsOf(keymap, s.match)
    .map((when) => ({ when, rules: rules.filter((r) => viewOf(r.when) === viewOf(when) && fits(r)) }))
    .filter((g) => g.rules.length);
  const go = (at: Address) => {
    store.lookAt(at);
    focusOn('#panel h2');
  };
  return (
    <>
      {s.when.length > 0 && !isScript(s) && <p className="lead">{t.panel.startIn(words.phrase(keymap, s.when))}</p>}
      {!count && !isScript(s) && !s.when.length && (
        <>
          <p className="lead">{t.panel.start}</p>
          <ol className="order">{t.panel.steps.map((step) => <li key={step}>{step}</li>)}</ol>
        </>
      )}
      <h2 tabIndex={-1}>{t.panel.all(rules.length)}</h2>
      <ScriptBand at={null} />
      {!count && <p className="hint">{t.panel.none}</p>}
      {rules.length >= WORTH_SEARCHING && (
        <input type="search" className="find" placeholder={t.panel.find} aria-label={t.panel.find} value={wanted} onChange={(e) => setWanted(e.target.value)} />
      )}
      {text && !groups.length && <p className="hint">{t.panel.findNone}</p>}
      {groups.map(({ when, rules: some }) => (
        <section key={viewOf(when)} aria-label={words.set(keymap, when)}>
          <h3>{words.set(keymap, when)}</h3>
          <ul className="rules">
            {some.map((rule) => {
              const at = { match: s.match, when: rule.when, key: rule.key };
              const place = isScript(s) ? places.get(addressId(at)) : null;
              return (
                <li key={rule.key}>
                  <button type="button" data-rule={rule.key} onClick={() => go(at)}>
                    <Sentence parts={sentence(t, rule.key, rule.action)} about={rule.key} />
                    {place && <small>{t.script.where(place.file === doc?.loaded.file ? '' : place.file, place.line)}</small>}
                  </button>
                </li>
              );
            })}
          </ul>
        </section>
      ))}
      {doc && doc.loaded.notes.length > 0 && (
        <section className="notes" aria-label={t.problems.notes}>
          <h3>{t.problems.notes}</h3>
          <ul>{doc.loaded.notes.map((n, i) => <li key={i} lang="en">{n.place && <b>{t.problems.where(n.place.file, n.place.line)}: </b>}{n.message}</li>)}</ul>
        </section>
      )}
    </>
  );
}
