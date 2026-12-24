// "You nearly had it", with the price of the change, where the reason is read.
import type { Offer } from '../typing/advice.ts';
import type { Words } from '../words/words.ts';
import { useStore, useWords } from './context.ts';
import { byKeyboard, focusField, PAD } from './focus.ts';

function advice(offer: Offer, words: Words): string {
  const { advice: say } = words.t;
  const key = words.key(offer.key);
  if (offer.blocked) return offer.want === 'hold' ? say.blockedHold(key, words.key(offer.other ?? ''), offer.to) : say.blockedTap(offer.to);
  return offer.want === 'hold' ? say.meantHold(key, offer.held, offer.to) : say.meantTap(offer.held, offer.to);
}

export function Offered({ offer }: { offer: Offer }) {
  const store = useStore();
  const words = useWords();
  return (
    <div className="offer">
      <p>{advice(offer, words)}</p>
      {!offer.blocked && (
        <button type="button" data-offer={offer.to} onClick={(e) => { store.acceptOffer(offer); if (!byKeyboard(e)) focusField(PAD); }}>
          {words.t.panel.setLimit(offer.to)}
        </button>
      )}
    </div>
  );
}
