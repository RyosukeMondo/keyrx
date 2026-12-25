// Every rule of this keyboard in words. A sentence leads to its key.
import { useState } from 'react';
import { addressId, addressIn, blockOf, pressed, viewOf, viewsOf, type Address, type Rule } from '../model/keymap.ts';
import { pendingOf } from '../store/pending.ts';
import { canEdit, docOf, draftOf, isScript, listLine, placeOf } from '../store/state.ts';
import { Mistake } from './Mistake.tsx';
import { sentence } from '../words/sentence.ts';
import { useApp, useStore, useWords } from './context.ts';
import { focusRule } from './focus.ts';
import { AppNote } from './AppNote.tsx';
import { ScriptBand } from './ScriptBand.tsx';
import { ToGather } from './Gather.tsx';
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
  const count = rules.length;
  const notYet = new Set(pendingOf(s).changes.map(addressId));
  const text = wanted.trim().toLowerCase();
  const fits = (rule: Rule) => !text || words.rule(keymap, rule, rule.action).toLowerCase().includes(text);
  const groups = viewsOf(keymap, s.match)
    .map((when) => ({ when, rules: rules.filter((r) => viewOf(r.when) === viewOf(when) && fits(r)) }))
    .filter((g) => g.rules.length);
  const go = (at: Address) => {
    store.lookAt(at);
    focusRule();
  };
  return (
    <>
      {s.when.length > 0 && !isScript(s) && <p className="lead">{t.panel.startIn(words.phrase(keymap, s.when))}</p>}
      {!count && !isScript(s) && !s.when.length && (
        <>
          <p className="lead">{t.panel.purpose}</p>
          <p className="lead">{t.panel.start}</p>
          <ol className="order">{t.panel.steps.map((step) => <li key={step}>{step}</li>)}</ol>
        </>
      )}
      <h2 tabIndex={-1}>{t.panel.all(count)}</h2>
      <ScriptBand at={null} />
      {!count && <p className="hint">{t.panel.none}</p>}
      {count >= WORTH_SEARCHING && (
        <input type="search" className="find" placeholder={t.panel.find} aria-label={t.panel.find} value={wanted} onChange={(e) => setWanted(e.target.value)} />
      )}
      {text && !groups.length && <p className="hint">{t.panel.findNone}</p>}
      {groups.map(({ when, rules: some }) => (
        <section key={viewOf(when)} aria-label={words.set(keymap, when)}>
          <h3>{words.set(keymap, when)}</h3>
          {viewOf(when) !== viewOf(s.when) && <AppNote when={when} />}
          <ul className="rules">
            {some.map((rule) => {
              const at = addressIn(s.match, rule);
              const place = isScript(s) ? placeOf(doc, at) : null;
              const list = listLine(doc, place, rule.key);
              return (
                <li key={addressId(at)}>
                  <button type="button" data-rule={pressed(rule).join('+')} onClick={() => go(at)}>
                    <Sentence parts={sentence(t, rule, rule.action)} about={rule.key} />
                    {notYet.has(addressId(at)) && <span className="tag mark">{t.panel.notYet}</span>}
                    {when.some((term) => term.is === 'app' && term.on) && <span className="tag">{t.view.notYet}</span>}
                    {place && <small>{t.script.where(place.file === doc?.loaded.file ? '' : place.file, place.line)}{list !== null && t.script.inList(words.key(rule.key), list)}</small>}
                  </button>
                </li>
              );
            })}
          </ul>
        </section>
      ))}
      {canEdit(s) && <ToGather text={t.chords.makeAny} />}
      {doc && doc.loaded.notes.length > 0 && (
        <section className="notes" aria-label={t.problems.notes}>
          <h3>{t.problems.notes}</h3>
          <ul>{doc.loaded.notes.map((n, i) => <li key={i}>{n.place && <b>{t.problems.where(n.place.file, n.place.line)}: </b>}<Mistake message={n.message} /></li>)}</ul>
        </section>
      )}
    </>
  );
}
