// "You nearly had it": settings that read the same typing the other way, and
// everything that comes with each of them, before its button and not after.
import { Fragment } from 'react';
import type { Effect, Offer, Way } from '../typing/advice.ts';
import type { KeyName } from '../model/keymap.ts';
import type { Words } from '../words/words.ts';
import { useStore, useWords } from './context.ts';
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
  if (set.is === 'pause') return advice.pricePause(name, set.ms);
  if (set.is === 'typing') return advice.priceTyping[set.typing](name, action.after);
  return want === 'hold' ? advice.priceLower(name, set.ms, action.tap === null ? null : words.key(action.tap)) : advice.priceHigher(set.ms);
}

function One({ way, offer, own }: { way: Way; offer: Offer; own: boolean }) {
  const store = useStore();
  const words = useWords();
  const { advice: say } = words.t;
  const { set, others, effect } = way;
  const key = words.key(offer.key);
  const does = set.is === 'typing' ? say.setTyping[set.typing] : set.is === 'pause' ? say.setPause(set.ms) : say.set(set.ms);
  return (
    <li data-way={set.is === 'typing' ? set.typing : set.is}>
      <button type="button" data-offer onClick={(e) => { store.acceptOffer(offer, set); if (!byKeyboard(e)) focusField(PAD); }}>
        {others.length > 0 ? say.anyway(does) : does}
      </button>
      <dl>
        {own && <div><dt>{say.thisTry}</dt><dd><Turns effect={effect} words={words} /></dd></div>}
        <div><dt>{say.price}</dt><dd>{priceOf(way, offer, words)}</dd></div>
        {others.length > 0 && (
          <div className="worse" data-worse={others.length}>
            <dt>{say.others}</dt>
            <dd>{others.map((other, i) => <span key={i} className="other">{other.held !== null && `${say.otherHeld(key, other.held)}: `}<Turns effect={other} words={words} /></span>)}</dd>
          </div>
        )}
      </dl>
    </li>
  );
}

export function Offered({ offer }: { offer: Offer }) {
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
    </div>
  );
}
