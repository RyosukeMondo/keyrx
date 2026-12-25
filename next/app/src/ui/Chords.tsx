// The rules that a key has together with others. They are shown, not changed:
// for now the file is the place to write them.
import { addressId, addressIn, blockOf, chordsOf } from '../model/keymap.ts';
import type { KeyName } from '../model/keymap.ts';
import { docOf, draftOf, isScript, placeOf } from '../store/state.ts';
import { sentence } from '../words/sentence.ts';
import { useApp, useStore, useWords } from './context.ts';
import { Sentence } from './Sentence.tsx';

export function Chords({ of }: { of: KeyName }) {
  const s = useApp();
  const store = useStore();
  const { t } = useWords();
  const doc = docOf(s);
  const keymap = draftOf(s);
  const chords = chordsOf(keymap, s.match, s.when, of).map((rule) => ({ rule, at: addressIn(s.match, rule) }));
  if (!doc || !chords.length) return null;
  return (
    <section id="chords" className="chords" aria-label={t.chords.title}>
      <h3 tabIndex={-1}>{t.chords.title}</h3>
      <ul>
        {chords.map(({ rule, at }) => {
          const place = placeOf(doc, at);
          return (
            <li key={addressId(at)}>
              <p><Sentence parts={sentence(t, rule, rule.action)} about={rule.key} /></p>
              {place && (
                <p className="hint">
                  {t.chords.written(t.script.where(place.file, place.line))}{' '}
                  <button type="button" className="link" onClick={() => void store.openInEditor(doc.loaded.name, place)}>{t.chords.open}</button>
                </p>
              )}
            </li>
          );
        })}
      </ul>
      <p className="hint">{t.chords.within(blockOf(keymap, s.match)?.chord_within ?? 0)} {!isScript(s) && t.chords.fixed}</p>
    </section>
  );
}
