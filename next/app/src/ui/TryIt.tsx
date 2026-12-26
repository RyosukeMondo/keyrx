// Type here and see what the computer gets, with the reason on the row.
import { useEffect, useRef, useState } from 'react';
import { isModifier, keyFromCode } from '../model/keys.ts';
import type { Card } from '../backend/types.ts';
import { ruleRef, sameKeymap, switches, type KeyName } from '../model/keymap.ts';
import { tryingOf } from '../store/inforce.ts';
import { draftOf, works } from '../store/state.ts';
import type { Entry } from '../typing/log.ts';
import { modifiersWith } from '../typing/together.ts';
import type { Words } from '../words/words.ts';
import { useApp, useStore, useWords } from './context.ts';
import { Either } from './Either.tsx';
import { focusOn, PAD } from './focus.ts';
import { Offered } from './Offered.tsx';
import { frontOf, Reason, reasonText } from './Reason.tsx';
import { Keys } from './Sentence.tsx';
import { useKeys } from './useKeys.ts';

const ms = (micros: number) => Math.round(micros / 1000);

function Pad() {
  const s = useApp();
  const store = useStore();
  const words = useWords();
  const { t } = words;
  const [takesTab, setTakesTab] = useState(false);
  const field = useKeys(
    'pad',
    (code, press) => {
      const key = keyFromCode(code, s.prefs.layout);
      if (key) store.tryKey(key, press);
    },
    store.releaseAll,
    takesTab,
  );
  const ask = s.when.length ? t.tryIt.askIn(words.phrase(draftOf(s), s.when)) : t.tryIt.ask;
  return (
    <div className="pad-line">
      <div id={PAD} className="field pad" role="application" aria-label={t.tryIt.label} aria-describedby="pad-hint" data-on={field.listening} {...field.props}>
        <strong>{t.tryIt.badge}</strong>
        <span className="ask"><Either one={field.listening} yes={ask} no={t.tryIt.idle} /></span>
        <small id="pad-hint"><Either one={field.listening} yes={takesTab ? t.tryIt.onTab : t.tryIt.on} no={tryingOf(s).setting.changed ? t.tryIt.draft : t.ear.off} /></small>
      </div>
      {s.entries.length > 0 && <button type="button" className="link" id="forget" onClick={() => { store.forget(); focusOn(`#${PAD}`); }}>{t.tryIt.forget}</button>}
      <label className="check"><input type="checkbox" checked={takesTab} onChange={(e) => setTakesTab(e.target.checked)} />{t.tryIt.withTab}</label>
    </div>
  );
}

/** It will not be decided any more. */
const isOver = (card: Card) => card.facts.some((f) => f.what === 'unplugged' || f.what === 'rules_changed');

/** What the computer got because of a key, in short. `alone`: nothing else was
 * typed meanwhile, so somebody may miss the key itself. */
function arrived(card: Card, entry: Entry, words: Words, alone: boolean, held: KeyName[]): string {
  const { t } = words;
  if (card.kind === 'undecided') return isOver(card) ? t.tryIt.never : t.tryIt.undecided;
  // Modifiers send themselves; it is the other keys that they change.
  const under = card.sent.every(isModifier) ? [] : held;
  if (under.length && card.sent.length) return words.chord([...under, ...card.sent]);
  if (card.sent.length) return card.sent.map((k) => (k === '•' ? k : words.chord([k]))).join(' + ');
  const rule = card.rule && ruleRef(entry.keymap, card.rule);
  if (!rule || !switches(rule.action) || card.kind === 'tap') return t.tryIt.nothingSent;
  const missed = rule.action.do === 'tap_hold' && alone && card.released !== null ? rule.action.tap : null;
  return missed === null ? t.tryIt.onlySwitch : t.tryIt.notTyped(words.key(missed));
}

/** The setting an entry was judged by, where it is another than before. */
function Judged({ entry, before }: { entry: Entry; before: Entry | undefined }) {
  const words = useWords();
  const { tryIt } = words.t;
  const { profile, match, split, changed } = entry.setting;
  const was = before?.setting;
  if (before && was?.profile === profile && was.match === match && was.split === split && was.changed === changed && sameKeymap(before.keymap, entry.keymap)) return null;
  // In a recording: rules that ran at that time, one set after the other.
  if (match === null) return <p className="judged">{words.t.record.judged(profile, before !== undefined)}</p>;
  const whose = split ? words.keyboards(match, split) : null;
  return <p className="judged">{tryIt.judged(profile ?? '', whose, changed, before !== undefined)}</p>;
}

interface RowProps {
  entry: Entry;
  before: Entry | undefined;
  entries: Entry[];
  open: boolean;
}

function Row({ entry, before, entries, open }: RowProps) {
  const s = useApp();
  const store = useStore();
  const words = useWords();
  const { t } = words;
  const { card, now, start } = entry;
  const alone = typedAlone(entry, entries);
  const got = arrived(card, entry, words, alone, modifiersWith(entry));
  const today = arrived(now, entry, words, alone, modifiersWith(entry, 'now'));
  // Only of its own rules: what others would have done is no news.
  const differs = entry.setting.profile === s.open && entry.setting.match === s.match && now.kind !== 'undecided' && today !== got;
  const names = [card.pressed === start && 'start', open && 'open'].filter(Boolean).join(' ');
  return (
    <li className={names} data-key={card.key} data-kind={card.kind} data-sent={card.sent.join(' ')}>
      <Judged entry={entry} before={before} />
      <div className="cells">
        <span>{card.key === '•' ? '•' : <Keys keys={[card.key]} />}{t.tryIt.kind[card.kind] && <small>{t.tryIt.kind[card.kind]}</small>}</span>
        <span className={card.sent.length ? 'got' : 'got none'}>{got}{differs && <span className="then">{t.tryIt.now(today, entry.setting.profile ?? '')}</span>}</span>
        <span className="why">
          <Reason said={card.because} entry={entry} />
          <button type="button" className="link" aria-expanded={open} onClick={() => store.toggleRow(entry.id)}>{open ? t.tryIt.whyClose : t.tryIt.whyOpen}</button>
        </span>
        <span className="time">{card.released === null ? (isOver(card) ? t.tryIt.cut : t.tryIt.down) : t.tryIt.ms(ms(card.released - card.pressed))}</span>
      </div>
      {open && (
        <ol className="steps" aria-label={t.tryIt.steps}>
          {card.steps.map((step, i) => <li key={i}><time>+{ms(step.at - start)}</time><span><Reason said={[step.said]} entry={entry} /></span></li>)}
        </ol>
      )}
    </li>
  );
}

const typedAlone = ({ id, card }: Entry, entries: Entry[]) =>
  !entries.some((o) => o.id !== id && o.card.pressed > card.pressed && (card.released === null || o.card.pressed < card.released));

function Rows({ entries }: { entries: Entry[] }) {
  const s = useApp();
  const { t } = useWords();
  const list = useRef<HTMLOListElement>(null);
  const count = entries.length;
  // The newest key is what one wants to see, unless an older one is being read.
  useEffect(() => {
    const box = list.current;
    if (!box) return;
    // In a low window the list itself can be out of sight.
    if (s.openRow === null) (box.parentElement?.querySelector('.offer') ?? box.lastElementChild)?.scrollIntoView({ block: 'nearest' });
    if (s.openRow === null) box.scrollTop = box.scrollHeight;
    else box.querySelector('li.open')?.scrollIntoView({ block: 'nearest' });
  }, [count, s.openRow, s.offer, s.recordedOffer]);
  if (!count) return <p className="empty">{s.source === 'try' ? <>{t.tryIt.empty}{t.tryIt.offScreen}</> : t.tryIt.emptyRecord}</p>;
  return (
    <>
      <div className="cells head" aria-hidden="true"><span>{t.tryIt.heads.key}</span><span>{t.tryIt.heads.got}</span><span>{t.tryIt.heads.why}</span><span>{t.tryIt.heads.time}</span></div>
      <ol id="rows" ref={list}>{entries.map((e, i) => <Row key={e.id} entry={e} before={entries[i - 1]} entries={entries} open={s.openRow === e.id} />)}</ol>
    </>
  );
}

function Said({ entries }: { entries: Entry[] }) {
  const s = useApp();
  const words = useWords();
  const last = entries.at(-1);
  const text = last && last.card.kind !== 'undecided' ? reasonText(last.card.because, last, words, frontOf(s)) : '';
  return <p className="sr" aria-live="polite">{text}</p>;
}

export function TryIt() {
  const s = useApp();
  const store = useStore();
  const { t } = useWords();
  const recording = s.status.recording !== null;
  const entries = s.source === 'try' ? s.entries : s.recorded;
  const offer = s.source === 'try' ? s.offer : s.recordedOffer;
  // Nobody knows of a service that does not answer.
  const stopped = !works(s) && s.status.mode !== 'offline' && s.status.mode !== 'unknown';
  return (
    <section className="try" aria-label={t.tryIt.label}>
      {recording && (
        <div className="seg" role="group" aria-label={t.tryIt.source}>
          {(['try', 'record'] as const).map((source) => (
            <button key={source} type="button" aria-pressed={s.source === source} data-source={source} onClick={() => store.source(source)}>
              {source === 'try' ? t.tryIt.sourceTry : t.tryIt.sourceRecord}
            </button>
          ))}
        </div>
      )}
      {s.source === 'try' && <Pad />}
      {s.source === 'try' && stopped && <p className="hint" data-stopped>{t.tryIt.stopped}</p>}
      {s.source === 'record' && s.inTheMiddle && <p className="hint">{t.record.middle}</p>}
      <Rows entries={entries} />
      {offer && <Offered offer={offer} />}
      <Said entries={entries} />
    </section>
  );
}
