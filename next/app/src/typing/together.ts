// What a row can say about other keys that were down with it.
import type { KeyName } from '../model/keymap.ts';
import type { Entry } from './log.ts';

/** The modifiers that programs saw as held when this key came. */
export const modifiersWith = (entry: Entry, which: 'card' | 'now' = 'card'): KeyName[] => entry[which].under.filter((k) => !entry[which].sent.includes(k));
