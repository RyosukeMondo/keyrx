// The file was saved elsewhere: said at once, also during a trial, with what
// changed; and where both sides changed the same place, somebody chooses.
import { changesOf, spotOf } from '../backend/changes.ts';
import { unreturnedOf, type Doc } from '../store/doc.ts';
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

/** What a trial left in the file, and the way to have it back. */
function NotBack({ doc }: { doc: Doc }) {
  const s = useApp();
  const store = useStore();
  const words = useWords();
  const { unreturned: t, comments } = words.t;
  const left = unreturnedOf(doc);
  if (!left || s.status.trialLeft !== null) return null;
  const split = doc.applied.keyboards.length > 1;
  const act = (run: () => void) => () => { run(); focusOn('#running'); };
  return (
    <div id="unreturned">
      <h2>{left.back.length ? t.title : t.titleComments}</h2>
      {left.back.length > 0 && <p>{t.rules}</p>}
      <ul>{left.back.map((change) => <li key={spotOf(change)}>{whoseText(words, split, change.match)}{changeText(words, doc.applied, change, true)}</li>)}</ul>
      {left.comments.length > 0 && <p>{t.comments}</p>}
      <ul>{left.comments.map(({ line, text }, n) => <li key={`${line} ${n}`}><code>{comments.line(line, text)}</code></li>)}</ul>
      <p className="ways">
        {left.back.length > 0 && <button type="button" id="put-back" onClick={act(() => store.putBack())}>{t.put}</button>}
        <button type="button" id="leave-file" onClick={act(() => store.leaveFile())}>{left.back.length ? t.leave : t.read}</button>
      </p>
    </div>
  );
}

export function Elsewhere() {
  const doc = docOf(useApp());
  const told = doc && (doc.news !== null || doc.conflicts.length > 0 || unreturnedOf(doc) !== null);
  // It is there before anything is in it, so that a screen reader tells it.
  return (
    <section id="elsewhere" className="elsewhere" role="status">
      {told && <><NotBack doc={doc} />{doc.conflicts.length > 0 && <Conflicts doc={doc} />}<News doc={doc} /></>}
    </section>
  );
}
