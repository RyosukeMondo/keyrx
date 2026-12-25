// Where the keyboard goes after a choice. With a mouse or a real key, the next
// thing is a field that listens; with Tab and Enter the focus stays near.
import type { MouseEvent } from 'react';
import { isChord, type Address } from '../model/keymap.ts';

export const EAR = 'ear';
export const PAD = 'pad';

/** Enter or Space pressed a button, not a pointer. */
export const byKeyboard = (event: MouseEvent): boolean => event.detail === 0;

/** After the next drawing, so that what appears can be reached. */
export function focusOn(selector: string): void {
  requestAnimationFrame(() => document.querySelector<HTMLElement>(selector)?.focus());
}

/** What the panel says of a rule: chords have a part of their own there. */
export const focusRule = (at: Pick<Address, 'with'>): void => focusOn(isChord(at) ? '#chords h3' : '#panel h2');

export const focusField = (id: typeof EAR | typeof PAD): void => focusOn(`#${id}`);
