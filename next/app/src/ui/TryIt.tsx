// Type here and see what the computer gets, with the reason on the row.
import { useEffect, useRef, useState } from 'react';
import { keyFromCode } from '../model/keys.ts';
import type { Card } from '../backend/types.ts';
import { ruleAt, sameKeymap, switches } from '../model/keymap.ts';
import { docOf, draftOf, pendingIn } from '../store/state.ts';
import type { Entry } from '../typing/log.ts';
import type { Words } from '../words/words.ts';
import { useApp, useStore, useWords } from './context.ts';
import { focusOn, PAD } from './focus.ts';
import { Offered } from './Offered.tsx';
import { Reason, reasonText } from './Reason.tsx';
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
    (code, press) => {
      const key = keyFromCode(code, s.prefs.layout);
      if (key) store.tryKey(key, press);
    },
    store.releaseAll,
    takesTab,
  );
  const blocked = s.plain === 'plain' ? null : t.ear.blocked[s.plain];
  const ask = s.when.length ? t.tryIt.askIn(words.phrase(draftOf(s), s.when)) : t.tryIt.ask;
  return (
    <div className="pad-line">
      { }
      <div id={PAD} className="field pad" role="application" aria-label={t.tryIt.label} aria-describedby="pad-hint" data-on={field.listening} {...field.props}>
        <strong>{t.tryIt.badge}</strong>
        <span className="ask">{field.listening ? ask : t.tryIt.idle}</span>
        <small id="pad-hint">{blocked ?? (field.listening ? (takesTab ? t.tryIt.onTab : t.tryIt.on) : pendingIn(docOf(s)).count ? t.tryIt.draft : t.ear.off)}</small>
      </div>
      {s.entries.length > 0 && <button type="button" className="link" id="forget" onClick={() => { store.forget(); focusOn(`#${PAD}`); }}>{t.tryIt.forget}</button>}
      <label className="check"><input type="checkbox" checked={takesTab} onChange={(e) => setTakesTab(e.target.checked)} />{t.tryIt.withTab}</label>
    </div>
  );
}

/** What the computer got because of a key, in short. `alone`: nothing else was
 * typed meanwhile, so somebody may miss the key itself. */
function arrived(card: Card, entry: Entry, words: Words, alone = false): string {
  const { t } = words;
  if (card.kind === 'undecided') return t.tryIt.undecided;
  if (card.sent.length) return card.sent.map((k) => (k === '•' ? k : words.chord([k]))).join(' + ');
  const at = card.line === null ? undefined : entry.rules[card.line];
  const rule = at && ruleAt(entry.keymap, at);
  if (!rule || !switches(rule.action) || card.kind === 'tap') return t.tryIt.nothingSent;
  const missed = rule.action.do === 'tap_hold' && alone && card.released !== null ? rule.action.tap : null;
  return missed === null ? t.tryIt.onlySwitch : t.tryIt.notTyped(words.key(missed));
}

/** The setting an entry was judged by, where it is another than before. */
function Judged({ entry, before }: { entry: Entry; before: Entry | undefined }) {
  const { tryIt } = useWords().t;
  const { profile, changed } = entry.setting;
  const same = before && before.setting.profile === profile && before.setting.changed === changed && sameKeymap(before.keymap, entry.keymap);
  if (same) return null;
  return <p className="judged">{before ? tryIt.judgedNew(profile, changed) : tryIt.judged(profile, changed)}</p>;
}

function Row({ entry, before, alone, open }: { entry: Entry; before: Entry | undefined; alone: boolean; open: boolean }) {
  const s = useApp();
  const store = useStore();
  const words = useWords();
  const { t } = words;
  const { card, now, start } = entry;
  const got = arrived(card, entry, words, alone);
  const today = arrived(now, entry, words, alone);
  // Only of its own profile: what another one would have done is no news.
  const differs = entry.setting.profile === s.open && now.kind !== 'undecided' && today !== got;
  const names = [card.pressed === start && 'start', open && 'open'].filter(Boolean).join(' ');
  return (
    <li className={names} data-key={card.key} data-kind={card.kind} data-sent={card.sent.join(' ')}>
      <Judged entry={entry} before={before} />
      <div className="cells">
        <span>{card.key === '•' ? '•' : <Keys keys={[card.key]} />}{t.tryIt.kind[card.kind] && <small>{t.tryIt.kind[card.kind]}</small>}</span>
        <span className={card.sent.length ? 'got' : 'got none'}>{got}{differs && <span className="then">{t.tryIt.now(today, entry.setting.profile)}</span>}</span>
        <span className="why">
          <Reason text={card.because} entry={entry} />
          <button type="button" className="link" aria-expanded={open} onClick={() => store.toggleRow(entry.id)}>{open ? t.tryIt.whyClose : t.tryIt.whyOpen}</button>
        </span>
        <span className="time">{card.released === null ? t.tryIt.down : t.tryIt.ms(ms(card.released - card.pressed))}</span>
      </div>
      {open && (
        <ol className="steps" aria-label={t.tryIt.steps}>
          {card.steps.map((step, i) => <li key={i}><time>+{ms(step.at - start)}</time><span><Reason text={step.text} entry={entry} /></span></li>)}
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
  }, [count, s.openRow, s.offer]);
  if (!count) return <p className="empty">{s.source === 'try' ? `${t.tryIt.empty}${t.tryIt.offScreen}` : t.tryIt.emptyRecord}</p>;
  return (
    <>
      <div className="cells head" aria-hidden="true"><span>{t.tryIt.heads.key}</span><span>{t.tryIt.heads.got}</span><span>{t.tryIt.heads.why}</span><span>{t.tryIt.heads.time}</span></div>
      <ol id="rows" ref={list}>{entries.map((e, i) => <Row key={e.id} entry={e} before={entries[i - 1]} alone={typedAlone(e, entries)} open={s.openRow === e.id} />)}</ol>
    </>
  );
}

function Said({ entries }: { entries: Entry[] }) {
  const words = useWords();
  const last = entries.at(-1);
  const text = last && last.card.kind !== 'undecided' ? reasonText(last.card.because, last, words) : '';
  return <p className="sr" aria-live="polite">{text}</p>;
}

export function TryIt() {
  const s = useApp();
  const store = useStore();
  const { t } = useWords();
  const recording = s.status.recording !== null;
  const entries = s.source === 'try' ? s.entries : s.recorded;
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
      {s.source === 'record' && s.inTheMiddle && <p className="hint">{t.record.middle}</p>}
      <Rows entries={entries} />
      {s.source === 'try' && s.offer && <Offered offer={s.offer} />}
      <Said entries={entries} />
    </section>
  );
}
