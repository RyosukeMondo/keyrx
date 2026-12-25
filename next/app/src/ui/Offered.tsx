// "You nearly had it": a limit that reads the same typing the other way, and
// everything that comes with it, before the button and not after.
import { Fragment } from 'react';
import type { Effect, Offer } from '../typing/advice.ts';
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

export function Offered({ offer }: { offer: Offer }) {
  const store = useStore();
  const words = useWords();
  const { advice: say } = words.t;
  const { want, held, to, tap, others } = offer;
  const key = words.key(offer.key);
  return (
    <div className="offer" data-want={want}>
      <div>
        <p>{want === 'hold' ? say.tapped(key, held) : say.held(key, held)}</p>
        <dl>
          <div><dt>{say.thisTry}</dt><dd><Turns effect={offer.effect} words={words} /></dd></div>
          <div><dt>{say.price}</dt><dd>{want === 'hold' ? say.priceLower(key, to, tap === null ? null : words.key(tap)) : say.priceHigher(to)}</dd></div>
          {others.length > 0 && (
            <div className="worse" data-worse={others.length}>
              <dt>{say.others}</dt>
              <dd>
                {others.map((effect, i) => <span key={i} className="other">{effect.held !== null && `${say.otherHeld(key, effect.held)}: `}<Turns effect={effect} words={words} /></span>)}
                <span className="other">{say.noneFits}</span>
              </dd>
            </div>
          )}
        </dl>
      </div>
      <button type="button" data-offer={to} onClick={(e) => { store.acceptOffer(offer); if (!byKeyboard(e)) focusField(PAD); }}>
        {say.set(to, others.length > 0)}
      </button>
    </div>
  );
}
