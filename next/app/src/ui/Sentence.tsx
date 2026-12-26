// A sentence with its keys drawn as keys: for reading, or with blanks to fill.
import type { MouseEvent } from 'react';
import type { KeyName } from '../model/keymap.ts';
import { draftOf } from '../store/state.ts';
import type { Part, SlotName, Value } from '../words/sentence.ts';
import { useApp, useWords } from './context.ts';

/** Several keys as `kbd`s; a screen reader gets their names in words. */
export function Keys({ keys, inTurn = false }: { keys: KeyName[]; inTurn?: boolean }) {
  const words = useWords();
  const say = (key: KeyName) => (keys.length > 1 && !inTurn && words.t.shortModifier[key]) || words.key(key);
  return (
    <span className="keys">
      {keys.map((key, i) => (
        <span key={`${i} ${key}`}>
          {i > 0 && <span className="joint">{inTurn ? words.t.inTurn : '+'}</span>}
          <kbd>
            {words.spokenKey(key) === words.key(key) ? say(key) : (
              <>
                <span aria-hidden="true">{say(key)}</span>
                <span className="sr">{words.spokenKey(key)}</span>
              </>
            )}
          </kbd>
        </span>
      ))}
    </span>
  );
}

function Filled({ slot, value, about }: { slot: SlotName; value: Value | null; about: KeyName }) {
  const words = useWords();
  const keymap = draftOf(useApp());
  if (value && 'keys' in value) return <Keys keys={value.keys} inTurn={value.inTurn ?? false} />;
  return <span className={value && 'layer' in value ? 'set' : undefined}>{words.slot(keymap, slot, value, about)}</span>;
}

/** A mark after a blank stays on its line: browsers break beside a button. */
function withMarks(parts: Part[]): { part: Part; mark: string }[] {
  let taken = 0;
  return parts.flatMap((part, i): { part: Part; mark: string }[] => {
    if ('text' in part) {
      const text = part.text.slice(taken);
      taken = 0;
      return text ? [{ part: { text }, mark: '' }] : [];
    }
    const next = parts[i + 1];
    const mark = next && 'text' in next ? /^[、。）,.)]+/.exec(next.text)?.[0] ?? '' : '';
    taken = mark.length;
    return [{ part, mark }];
  });
}

export function Sentence({ parts, about }: { parts: Part[]; about: KeyName }) {
  return (
    <span className="sentence">
      {withMarks(parts).map(({ part, mark }, i) =>
        'text' in part ? <span key={i}>{part.text}</span> : <span key={i} className="kept"><Filled {...part} about={about} />{mark}</span>)}
    </span>
  );
}

interface BlanksProps {
  parts: Part[];
  about: KeyName;
  active: SlotName | null;
  onPick: (slot: SlotName, event: MouseEvent) => void;
}

/** Every blank is a button; of the subject only that of a chord. */
export function Blanks({ parts, about, active, onPick }: BlanksProps) {
  const { t } = useWords();
  return (
    <span className="sentence">
      {withMarks(parts).map(({ part, mark }, i) => {
        if ('text' in part) return <span key={i}>{part.text}</span>;
        const chord = part.slot === 'key' && part.value !== null && 'keys' in part.value && part.value.keys.length > 1;
        if (part.slot === 'key' && !chord) return <span key={i} className="kept"><Filled {...part} about={about} />{mark}</span>;
        const label = part.slot === 'key' ? t.chords.change : t.panel.choose[part.slot];
        return (
          <span key={i} className={mark ? 'kept' : undefined}>
            <button type="button" className={part.value ? 'blank' : 'blank empty'} data-slot={part.slot} aria-pressed={active === part.slot} title={label} onClick={(e) => onPick(part.slot, e)}>
              <span className="sr">{label}: </span>
              <Filled {...part} about={about} />
            </button>
            {mark}
          </span>
        );
      })}
    </span>
  );
}
