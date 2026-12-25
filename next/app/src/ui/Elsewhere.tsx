// The file was saved elsewhere: said at once, also during a trial, with what
// changed; and where both sides changed the same place, somebody chooses.
import { changesOf, spotOf } from '../backend/changes.ts';
import type { Doc } from '../store/doc.ts';
import { sameKeymap } from '../model/keymap.ts';
import { pendingBetween } from '../store/pending.ts';
import { docOf, triedOf } from '../store/state.ts';
import { changeText, thereText, whoseText } from './change-text.ts';
import { useApp, useStore, useWords } from './context.ts';
import { focusOn } from './focus.ts';

function Conflicts({ doc }: { doc: Doc }) {
  const store = useStore();
  const words = useWords();
  const { elsewhere: t } = words.t;
  const split = doc.draft.keyboards.length > 1;
  const settle = (n: number, mine: boolean) => {
    const conflict = doc.conflicts[n];
    if (conflict) store.settle(conflict, mine);
    focusOn(doc.conflicts.length > 1 ? '#elsewhere button' : '#running');
  };
  return (
    <div id="conflicts" role="group" aria-label={t.conflict(doc.conflicts.length)}>
      <h2>{t.conflict(doc.conflicts.length)}</h2>
      <ul>
        {doc.conflicts.map(({ change, there, mine }, n) => {
          const [here, file] = [changeText(words, doc.draft, change, true), thereText(words, doc.applied, change, there)];
          return (
            <li key={spotOf(change)} data-conflict={n}>
              <b>{whoseText(words, split, change.match)}</b>
              <p><span><small>{t.here}</small> {here}{!mine && <small> {t.onlyFile}</small>}</span>{mine && <button type="button" data-take="here" aria-label={`${t.takeHere}: ${here}`} onClick={() => settle(n, true)}>{t.takeHere}</button>}</p>
              <p><span><small>{t.file}</small> {file}</span><button type="button" data-take="file" aria-label={`${t.takeFile}: ${file}`} onClick={() => settle(n, false)}>{t.takeFile}</button></p>
            </li>
          );
        })}
      </ul>
    </div>
  );
}

function News({ doc }: { doc: Doc }) {
  const s = useApp();
  const store = useStore();
  const words = useWords();
  const { elsewhere: t } = words.t;
  if (!doc.news) return null;
  const { keymap: before } = doc.news;
  const all = changesOf(before, doc.applied);
  const split = Math.max(before.keyboards.length, doc.applied.keyboards.length) > 1;
  const mine = pendingBetween(doc.applied, doc.draft).count;
  const tried = triedOf(s, s.open);
  return (
    <div id="news">
      <h2>{t.title}</h2>
      {all.length ? <p>{t.changed}</p> : <p>{t.sameRules}</p>}
      <ul>
        {all.map((change) => (
          <li key={spotOf(change)} data-news={'key' in change ? change.key : change.what}>
            {whoseText(words, split && change.what !== 'keyboard', change.match)}{changeText(words, change.what === 'rule' && change.now ? doc.applied : before, change, true)}
            {change.what !== 'keyboard' && <small> {t.before(changeText(words, before, change, false))}</small>}
          </li>
        ))}
      </ul>
      <p className="ways">
        <span>{tried && !sameKeymap(tried, doc.applied) && t.notTried}{mine > 0 && t.kept(mine)}</span>
        <button type="button" id="seen" onClick={() => { store.seen(); focusOn('#running'); }}>{t.seen}</button>
      </p>
    </div>
  );
}

export function Elsewhere() {
  const doc = docOf(useApp());
  const told = doc && (doc.news !== null || doc.conflicts.length > 0);
  // It is there before anything is in it, so that a screen reader tells it.
  return (
    <section id="elsewhere" className="elsewhere" role="status">
      {told && <>{doc.conflicts.length > 0 && <Conflicts doc={doc} />}<News doc={doc} /></>}
    </section>
  );
}
