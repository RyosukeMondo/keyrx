// What the engine decided about a key, without words: `facts` in the answer to
// `why`, docs/rebuild/21-linux-host.md. The engine in the page says the same.
import type { KeyName } from '../model/keymap.ts';

/** The place of a rule in the rules that were running, counted from 0. */
export interface RuleRef {
  block: number;
  rule: number;
}

export type Outcome = 'tap' | 'hold' | 'nothing';
export type Because = 'released_early' | 'time_up' | 'other_key_typed' | 'same_hand' | 'just_typed' | 'too_many_waiting';

type Of =
  | { what: 'input' | 'resumes' | 'sent' | 'shared'; key: KeyName; press: boolean }
  | { what: 'repeat' | 'passed_through' | 'chord' | 'again'; key: KeyName }
  | { what: 'waits'; key: KeyName; press: boolean; behind: KeyName; keyboard: number }
  | { what: 'skipped'; rule: RuleRef; term: number }
  | { what: 'matched'; rule: RuleRef }
  | { what: 'released_as_pressed'; key: KeyName; rule: RuleRef | null }
  | { what: 'gathers'; key: KeyName; within: number }
  | { what: 'alone'; key: KeyName; why: 'time_up' | 'released' | 'other_key'; other: KeyName | null }
  | { what: 'joins'; key: KeyName; rule: RuleRef; first: KeyName }
  | { what: 'decided'; key: KeyName; rule: RuleRef; outcome: Outcome; why: Because; other: KeyName | null; after: number; limit: number }
  | { what: 'layer'; layer: string; on: boolean }
  | { what: 'layer_shared'; layer: string }
  | { what: 'latched'; modifier: KeyName }
  | { what: 'not_latched'; modifier: KeyName; why: 'used' | 'used_elsewhere' | 'held' | 'pressed_again' }
  | { what: 'outlasts'; modifier: KeyName; behind: KeyName; keyboard: number }
  | { what: 'unlatched'; modifier: KeyName; why: 'used' | 'cancelled' | 'pressed_again' | 'time_up' };

/** `at`: microseconds since the start, like `pressed` of a card. */
export type Fact = Of & { at: number };
