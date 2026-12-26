// The rules that a key has together with others, and for one of them the time
// in which its keys go down, with what that costs.
import { addressId, addressIn, blockOf, chordsOf, isChord, longerThan, pressed, type Address, type KeyName } from '../model/keymap.ts';
import { canEdit, draftOf } from '../store/state.ts';
import { sentence } from '../words/sentence.ts';
import { useApp, useStore, useWords } from './context.ts';
import { focusRule } from './focus.ts';
import { ToGather } from './Gather.tsx';
import { NumberField } from './NumberField.tsx';
import { Sentence } from './Sentence.tsx';

/** Longer than anybody takes to press a few keys at once. */
const MOST = 1000;

export function Chords({ of }: { of: KeyName }) {
  const s = useApp();
  const store = useStore();
  const { t } = useWords();
  const keymap = draftOf(s);
  const chords = chordsOf(keymap, s.match, s.when, of).map((rule) => ({ rule, at: addressIn(s.match, rule) }));
  if (!chords.length && !canEdit(s)) return null;
  return (
    <section id="chords" className="chords" aria-label={t.chords.title}>
      <h3>{t.chords.title}</h3>
      {chords.length > 0 && (
        <ul className="rules">
          {chords.map(({ rule, at }) => (
            <li key={addressId(at)}>
              <button type="button" data-chord={pressed(rule).join('+')} onClick={() => { store.lookAt(at); focusRule(); }}>
                <Sentence parts={sentence(t, rule, rule.action)} about={rule.key} />
              </button>
            </li>
          ))}
        </ul>
      )}
      {chords.length > 0 && <p className="hint">{t.chords.within(blockOf(keymap, s.match)?.chord_within ?? 0)}</p>}
      {canEdit(s) && <ToGather text={t.chords.make} />}
    </section>
  );
}

/** The time for all keys of a chord: one for all chords of these keyboards. */
export function Within({ at }: { at: Address }) {
  const s = useApp();
  const store = useStore();
  const words = useWords();
  const { t } = words;
  const keymap = draftOf(s);
  const block = blockOf(keymap, at.match);
  if (!block) return null;
  const ms = block.chord_within;
  const count = block.rules.filter(isChord).length;
  const longer = longerThan(keymap, at).map((rule) => words.chord(pressed(rule)));
  return (
    <section id="within" className="timing" aria-label={t.chords.time}>
      <h3>{t.chords.time}</h3>
      {canEdit(s) && (
        <p className="line">
          <NumberField value={ms} most={MOST} step={10} label={`${t.chords.time}（${t.panel.ms}）`} onDone={(next) => store.within(at.match, next)} />
          {t.panel.ms} <span className="hint">{t.panel.enter}</span>
        </p>
      )}
      <p className="hint">{t.chords.within(ms)}</p>
      <p className="hint" data-price>{t.chords.price(pressed(at).map(words.key), ms)}</p>
      {longer.length > 0 && <p className="hint">{t.chords.longer(words.chord(pressed(at)), longer, ms)}</p>}
      {count > 1 && <p className="hint">{t.chords.all(count)}</p>}
    </section>
  );
}
