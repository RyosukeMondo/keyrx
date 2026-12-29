// Beside the picture: the selected key as a sentence with blanks, or every
// rule as a sentence that leads to its key.
import type { MouseEvent } from 'react';
import { FORMS, linesFor, PRESSABLE, sentence, type Kind, type SlotName, type Value } from '../words/sentence.ts';
import { blockOf, DEFAULT_AFTER, isChord, viewOf } from '../model/keymap.ts';
import { actionAt, canEdit, docOf, draftOf, idleOf, orphansOf, subjectAction, subjectOf, type Editing } from '../store/state.ts';
import { Chords, Within } from './Chords.tsx';
import { Chooser } from './Chooser.tsx';
import { useApp, useStore, useWords } from './context.ts';
import { byKeyboard, EAR, focusField, focusOn } from './focus.ts';
import { Gather, goOn } from './Gather.tsx';
import { RuleList } from './RuleList.tsx';
import { ScriptBand } from './ScriptBand.tsx';
import { Blanks, Sentence } from './Sentence.tsx';
import { Timing } from './Timing.tsx';

const MAIN_KINDS: Kind[] = ['swap', 'tap_hold', 'shortcut'];
const MORE_KINDS: Kind[] = ['unshifted', 'once', 'type', 'layer', 'toggle'];

function Kinds({ now }: { now: Kind | null }) {
  const s = useApp();
  const store = useStore();
  const { t } = useWords();
  const ruled = subjectAction(s) !== null;
  const chord = s.mates.length > 0;
  const [main, more] = [MAIN_KINDS, MORE_KINDS].map((kinds) => kinds.filter((kind) => !chord || FORMS[kind].chord));
  const button = (kind: Kind) => (
    <button key={kind} type="button" data-kind={kind} data-first={kind === 'swap' || undefined} aria-pressed={kind === now}
      onClick={(e) => { store.kind(kind); if (!byKeyboard(e)) focusField(EAR); }}>
      {t.kinds[kind]}
    </button>
  );
  return (
    <div className="kinds" role="group" aria-label={t.panel.what}>
      {main?.map(button)}
      <details open={now !== null && more?.includes(now)}>
        <summary>{t.moreKinds}</summary>
        {more?.map(button)}
      </details>
      <button type="button" data-kind="printed" disabled={!ruled} onClick={(e) => { store.backToPrinted(); if (byKeyboard(e)) focusOn('#panel [data-first]'); }}>
        {chord ? t.chords.remove : t.backToPrinted}
      </button>
    </div>
  );
}

/** From "hold it for other keys" to choosing these keys. */
function ToSet() {
  const s = useApp();
  const store = useStore();
  const words = useWords();
  const { t } = words;
  const action = subjectAction(s);
  const layer = action?.do === 'layer' || action?.do === 'toggle' ? action.layer : action?.do === 'tap_hold' && 'layer' in action.hold ? action.hold.layer : null;
  if (layer === null) return null;
  const when = [{ is: 'layer' as const, layer, on: true }];
  const keymap = draftOf(s);
  const count = blockOf(keymap, s.match)?.rules.filter((r) => viewOf(r.when) === viewOf(when)).length ?? 0;
  return (
    <button type="button" className="wide onward" data-onward onClick={(e) => { store.look(when); if (byKeyboard(e)) focusOn('#panel h2'); else focusField(EAR); }}>
      <b>{t.panel.openSet(words.phrase(keymap, when))}</b>
      <span>{t.panel.openSetCount(count)}</span>
    </button>
  );
}

function KeyPanel() {
  const s = useApp();
  const store = useStore();
  const words = useWords();
  const { t } = words;
  const at = subjectOf(s);
  if (!at) return null;
  const { key } = at;
  const chord = isChord(at);
  const { editing } = s;
  const action = subjectAction(s);
  const usual = s.when.length && !action && !chord ? actionAt(s, key, []) : null;
  const writing = editing !== null && (action !== null || editing.slot !== null);
  const pick = (slot: SlotName, e: MouseEvent) => {
    if (slot === 'key') {
      store.gather(true);
      return goOn(e, '#panel h2');
    }
    store.slot(slot);
    if (slot === 'after') focusOn('#after');
    // With the mouse the next thing is the real key; Tab goes on from here.
    else if (PRESSABLE.includes(slot) && !byKeyboard(e)) focusField(EAR);
    else focusOn('.chooser button');
  };
  const orphans = orphansOf(docOf(s));
  return (
    <>
      <button type="button" className="link back" onClick={() => { store.unselect(); focusOn('#panel h2'); }}>
        <span aria-hidden="true">‹ </span>{t.panel.all(blockOf(draftOf(s), s.match)?.rules.length ?? 0)}
      </button>
      {s.when.length > 0 && <p className="where">{words.set(draftOf(s), s.when)}</p>}
      <h2 tabIndex={-1} className="writing">
        {writing
          ? linesFor(t, at, editing.kind, editing.values).map((parts, i) => (
              <span key={i} className="sentence-line">
                <Blanks parts={parts} about={key} active={editing.slot} onPick={pick} />
              </span>
            ))
          : <Sentence parts={sentence(t, at, action)} about={key} />}
      </h2>
      {usual && <p className="hint">{t.panel.usual} <Sentence parts={sentence(t, { key, with: [] }, usual)} about={key} /></p>}
      {canEdit(s) ? (
        <>
          <Kinds now={writing ? editing.kind : null} />
          {chord && <p className="hint">{t.chords.noHold}</p>}
          {orphans > 0 && <p className="hint">{t.panel.orphans(orphans, orphans - idleOf(docOf(s)).length)}</p>}
          {editing?.slot && <Chooser key={`${key} ${s.mates.join(' ')} ${editing.kind} ${editing.slot}`} slot={editing.slot} />}
          <ToSet />
          {(editing?.kind === 'tap_hold' || editing?.kind === 'once') && <Timing after={after(editing.values.after)} mayBeNever={mayBeNever(editing)} />}
        </>
      ) : (
        <ScriptBand at={action ? at : null} />
      )}
      {!chord ? <Chords of={key} /> : action && <Within at={at} />}
    </>
  );
}

const after = (value: Value | undefined): number | null => (value && 'ms' in value ? value.ms : DEFAULT_AFTER);

/** A tap-hold key that no other key can make a hold needs its time. */
const mayBeNever = ({ kind, values: { typing } }: Editing) => kind === 'tap_hold' && !(typing && 'typing' in typing && typing.typing === 'ignored');

export function Panel() {
  const s = useApp();
  const { t } = useWords();
  return (
    <aside id="panel" className="panel" aria-label={t.panel.label}>
      {s.gathering ? <Gather /> : s.selected === null ? <RuleList /> : <KeyPanel />}
    </aside>
  );
}
