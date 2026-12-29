// "You nearly had it": settings that read the same typing the other way, and
// everything that comes with each of them, before its button and not after.
import { Fragment } from 'react';
import type { Effect, Offer, Way } from '../typing/advice.ts';
import { isOfChord, type AnyOffer, type ChordOfferAt, type OfferAt } from '../store/offers.ts';
import { canEdit, docOf, placeOf } from '../store/state.ts';
import { pressed, type KeyName } from '../model/keymap.ts';
import type { Words } from '../words/words.ts';
import { useApp, useStore, useWords } from './context.ts';
import { byKeyboard, focusField, PAD } from './focus.ts';
import { Keys } from './Sentence.tsx';

function Typed({ keys, words }: { keys: KeyName[]; words: Words }) {
  // Not as a list in turn: its arrows would read as "becomes".
  return keys.length ? keys.map((key, i) => <Fragment key={i}>{' '}<Keys keys={[key]} /></Fragment>) : <span>{words.language === 'en' && ' '}{words.t.tryIt.typedNothing}</span>;
}

/** "now Space H, then ←" */
function Turns({ effect, words }: { effect: Effect; words: Words }) {
  const { advice, andThen } = words.t;
  return <>{advice.now}<Typed keys={effect.was} words={words} />{andThen}<b>{advice.then}<Typed keys={effect.then} words={words} /></b></>;
}

function priceOf({ set }: Way, { key, want, action }: Offer, words: Words): string {
  const { advice } = words.t;
  const name = words.key(key);
  if (set.is === 'pause') return want === 'tap' ? advice.pricePause(name, set.ms) : advice.priceNoPause(name, set.ms);
  if (set.is === 'typing') return advice.priceTyping[set.typing](name, action.after);
  return want === 'hold' ? advice.priceLower(name, set.ms, action.tap.length ? words.chord(action.tap) : null) : advice.priceHigher(set.ms);
}

function Worse({ others, name }: { others: Effect[]; name: string }) {
  const words = useWords();
  const { advice: say } = words.t;
  if (!others.length) return null;
  return (
    <div className="worse" data-worse={others.length}>
      <dt>{say.others}</dt>
      <dd>{others.map((other, i) => <span key={i} className="other">{other.held !== null && `${say.otherHeld(name, other.held)}: `}<Turns effect={other} words={words} /></span>)}</dd>
    </div>
  );
}

function One({ way, offer, own }: { way: Way; offer: OfferAt; own: boolean }) {
  const editable = canEdit(useApp());
  const store = useStore();
  const words = useWords();
  const { advice: say } = words.t;
  const { set, others, effect } = way;
  const key = words.key(offer.key);
  const does = set.is === 'typing' ? say.setTyping[set.typing] : set.is === 'pause' ? (offer.want === 'tap' ? say.setPause(set.ms) : say.setNoPause(set.ms)) : say.set(set.ms);
  return (
    <li data-way={set.is === 'typing' ? set.typing : set.is}>
      {!editable && <b className="does">{does}</b>}
      {editable && <button type="button" data-offer onClick={(e) => { store.acceptOffer(offer, set); if (!byKeyboard(e)) focusField(PAD); }}>
        {others.length > 0 ? say.anyway(does) : does}
      </button>}
      <dl>
        {own && <div><dt>{say.thisTry}</dt><dd><Turns effect={effect} words={words} /></dd></div>}
        <div><dt>{say.price}</dt><dd>{priceOf(way, offer, words)}</dd></div>
        <Worse others={others} name={key} />
      </dl>
    </li>
  );
}

/** A script is only read here: where it says so is all that can be offered. */
function InScript({ offer }: { offer: AnyOffer }) {
  const s = useApp();
  const store = useStore();
  const { t } = useWords();
  const doc = docOf(s);
  const place = placeOf(doc, offer.at);
  if (canEdit(s) || !doc) return null;
  return (
    <p className="hint">
      {t.advice.inScript}{' '}
      <button type="button" className="link" onClick={() => void store.openInEditor(doc.loaded.name, place)}>{place ? t.script.open(place.line) : t.script.openFile}</button>
    </p>
  );
}

/** Another time for keys pressed together. */
function OfChord({ offer }: { offer: ChordOfferAt }) {
  const editable = canEdit(useApp());
  const store = useStore();
  const words = useWords();
  const { advice: say, chords } = words.t;
  const { want, gap, within, to, effect, others } = offer;
  const keys = words.chord(pressed(offer.at));
  const does = chords.setTo(to);
  return (
    <div className="offer" data-want={want}>
      <p>{want === 'together' ? chords.late(keys, gap, within) : chords.rolled(keys, gap)}</p>
      <ul>
        <li data-way="within">
          {editable ? (
            <button type="button" data-offer onClick={(e) => { store.within(offer.at.match, to); if (!byKeyboard(e)) focusField(PAD); }}>{others.length > 0 ? say.anyway(does) : does}</button>
          ) : <b className="does">{does}</b>}
          <dl>
            <div><dt>{say.thisTry}</dt><dd><Turns effect={effect} words={words} /></dd></div>
            <div><dt>{say.price}</dt><dd>{want === 'together' ? chords.priceMore(keys, to) : chords.priceLess(keys, to)}</dd></div>
            <Worse others={others} name={keys} />
          </dl>
        </li>
      </ul>
      <InScript offer={offer} />
    </div>
  );
}

export function Offered({ offer }: { offer: AnyOffer }) {
  return isOfChord(offer) ? <OfChord offer={offer} /> : <OfKey offer={offer} />;
}

function OfKey({ offer }: { offer: OfferAt }) {
  const words = useWords();
  const { advice: say } = words.t;
  const { want, held, ways } = offer;
  // Mostly all of them do the same to the try it is about.
  const [first] = ways;
  const alike = ways.every(({ effect }) => effect.then.join() === first?.effect.then.join());
  return (
    <div className="offer" data-want={want}>
      <p>{say[want === 'hold' ? 'tapped' : 'held'](words.key(offer.key), held, ways.length)}</p>
      {alike && first && <dl><div><dt>{say.thisTry}</dt><dd><Turns effect={first.effect} words={words} /></dd></div></dl>}
      <ul>{ways.map((way, i) => <One key={i} way={way} offer={offer} own={!alike} />)}</ul>
      <InScript offer={offer} />
    </div>
  );
}
