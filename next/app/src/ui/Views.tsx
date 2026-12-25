// Which set of keys the picture shows: the usual one, or "while Space is held".
import { viewOf, viewsOf } from '../model/keymap.ts';
import { draftOf } from '../store/state.ts';
import { useApp, useStore, useWords } from './context.ts';
import { EAR, focusField } from './focus.ts';

/** More than this and the rest goes into a list. */
const TABS = 4;

export function Views() {
  const s = useApp();
  const store = useStore();
  const words = useWords();
  const keymap = draftOf(s);
  const views = viewsOf(keymap, s.match);
  const now = viewOf(s.when);
  if (!views.some((v) => viewOf(v) === now)) views.push(s.when);
  const tabs = views.length > TABS ? views.slice(0, TABS - 1) : views;
  const rest = views.slice(tabs.length);
  const inRest = rest.findIndex((v) => viewOf(v) === now);
  return (
    <div className="views" role="group" aria-label={words.t.view.label}>
      {tabs.map((when) => (
        <button key={viewOf(when)} type="button" aria-pressed={viewOf(when) === now} data-view={viewOf(when) || 'usual'}
          onClick={(e) => { store.look(when); if (e.detail) focusField(EAR); }}>
          {when.length ? words.phrase(keymap, when) : words.t.view.usualTab}
          {when.some((term) => term.is === 'app' && term.on) && <small>{`（${words.t.view.notYet}）`}</small>}
        </button>
      ))}
      {rest.length > 0 && (
        <select aria-label={words.t.view.others} data-chosen={inRest >= 0} value={inRest} onChange={(e) => store.look(rest[Number(e.target.value)] ?? [])}>
          <option value={-1} disabled>{`${words.t.view.others}（${rest.length}）`}</option>
          {rest.map((when, i) => <option key={viewOf(when)} value={i}>{words.phrase(keymap, when)}</option>)}
        </select>
      )}
    </div>
  );
}
