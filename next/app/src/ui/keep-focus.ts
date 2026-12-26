// Who steers with keys or a screen reader keeps a place. When the button that
// has the focus goes or is switched off, the browser puts the focus on the page,
// and Tab begins at the top again. Then the thing beside it gets the focus.

interface Place {
  at: HTMLElement;
  /** What it is in, the nearest first, and which of the things in there it is. */
  around: { box: HTMLElement; nth: number }[];
  /** Where somebody was before the dialog that this place is in. */
  before: Place | null;
}

const isOff = (at: HTMLElement): boolean => at.matches(':disabled') || at.closest('[inert]') !== null;

/** Fields that listen for keys are not among them: nobody asked for one. */
const thingsIn = (box: HTMLElement): HTMLElement[] =>
  [...box.querySelectorAll<HTMLElement>('button, a[href], input, select, summary')].filter((at) => !isOff(at) && at.getClientRects().length > 0);

function placeOf(at: HTMLElement, was: Place | null): Place {
  const around: Place['around'] = [];
  for (let box = at.parentElement; box; box = box.parentElement) around.push({ box, nth: thingsIn(box).indexOf(at) });
  const dialog = at.closest('dialog');
  const before = !dialog ? null : was && dialog.contains(was.at) ? was.before : was;
  return { at, around, before };
}

function besides({ at, around, before }: Place): HTMLElement | undefined {
  if (before && !at.isConnected) return isUsable(before.at) ? before.at : besides(before);
  for (const { box, nth } of around) {
    const things = box.isConnected ? thingsIn(box) : [];
    const next = things[Math.min(Math.max(nth, 0), things.length - 1)];
    if (next) return next;
  }
  return undefined;
}

/** What got the focus only because the thing beside it went. */
let given: HTMLElement | null = null;

/** Nobody chose what has the focus now: who has something to ask may take it. */
export const isAdrift = (): boolean => [null, document.body, given].includes(document.activeElement as HTMLElement | null);

const isUsable = (at: HTMLElement): boolean => at.isConnected && !isOff(at);

/** Looks after the focus until the returned function is called. */
export function keepFocus(): () => void {
  const over = new AbortController();
  const listen = { capture: true, signal: over.signal };
  let place: Place | null = null;
  let byPointer = false;
  let asked = false;
  document.addEventListener('pointerdown', () => { byPointer = true; }, listen);
  document.addEventListener('keydown', () => { byPointer = false; }, listen);
  // A screen reader presses a button without a pointer and without a key.
  document.addEventListener('click', (e) => { if (e.detail === 0) byPointer = false; }, listen);
  document.addEventListener('focusin', ({ target }) => { given = null; if (target instanceof HTMLElement) place = placeOf(target, place); }, listen);
  // Who types into it has chosen it.
  document.addEventListener('input', () => { given = null; }, listen);
  const look = () => {
    asked = false;
    const now = document.activeElement;
    const isLost = now === null || now === document.body || (now === place?.at && isOff(place.at));
    if (!isLost || !place || byPointer || isUsable(place.at)) return;
    const next = besides(place);
    next?.focus();
    given = next ?? null;
  };
  // After the drawing, and after whoever wants the focus somewhere else.
  const watch = new MutationObserver(() => {
    if (!asked) requestAnimationFrame(look);
    asked = true;
  });
  watch.observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ['disabled', 'inert'] });
  return () => { over.abort(); watch.disconnect(); };
}
