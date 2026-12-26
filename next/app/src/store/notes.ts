// What was done last, told beside the buttons. A note is kept as what happened,
// not as a text: whether it is still true is asked each time it is drawn, and
// one that is not true any more is not shown.
import { effective, numbered, sameKeymap, type Keymap } from '../model/keymap.ts';
import type { Comment } from '../backend/changes.ts';
import type { SavedRecording, TrialEnd } from '../backend/types.ts';
import type { Texts } from '../words/ja.ts';
import type { Words } from '../words/words.ts';
import { unreturnedOf } from './doc.ts';
import { failureText, matters } from './failure.ts';
import { pendingOf } from './pending.ts';
import { docOf, draftOf, type State } from './state.ts';

/** What every key went through, and whether it was paused. */
export interface Before {
  profile: string | null;
  keymap: Keymap | null;
  stopped: boolean;
}

export type Note =
  | { is: 'undone' | 'redone' | 'dropped'; profile: string | null; draft: Keymap }
  /** `asked`: somebody pressed "keep". `lasts`: it is known to be written down.
   * `removed`: the comments that went with it. */
  | { is: 'kept'; profile: string; keymap: Keymap; asked: boolean; lasts: boolean; removed: Comment[] }
  | { is: 'back'; how: TrialEnd; profile: string; before: Before }
  /** The page was read again in a trial; what was tried is in the draft now. */
  | { is: 'reloaded'; profile: string; draft: Keymap }
  /** The file was another one when it was to be written. */
  | { is: 'overtaken'; profile: string; draft: Keymap }
  | { is: 'copied'; name: string; using: string | null }
  | { is: 'opened'; profile: string | null; editor: boolean }
  | { is: 'saved'; saved: SavedRecording }
  | { is: 'erased'; saved: SavedRecording | null };

const runs = ({ status: { running } }: State, keymap: Keymap | null, profile: string | null): boolean =>
  !running || (running.profile === profile && keymap !== null && sameKeymap(effective(running.keymap), effective(keymap)));

/** Changes that are not applied, or that nobody can apply before choosing. */
const isChanged = (s: State, profile: string) => pendingOf(s, profile).count > 0 || Boolean(s.docs[profile]?.conflicts.length);

export function holds(s: State, note: Note): boolean {
  const { status } = s;
  switch (note.is) {
    case 'overtaken':
    case 'reloaded':
    case 'undone':
    case 'redone':
    case 'dropped': return s.open === note.profile && draftOf(s) === note.draft;
    case 'kept': return status.trialLeft === null && status.profile === note.profile && runs(s, note.keymap, note.profile) && !isChanged(s, note.profile);
    case 'back': return status.trialLeft === null && status.profile === note.before.profile && runs(s, note.before.keymap, note.before.profile);
    case 'copied': return s.open === note.name && status.profile === note.using;
    case 'opened': return s.open === note.profile;
    case 'saved': return status.recording !== null && s.saved === note.saved;
    case 'erased': return status.recording === null && status.mode !== 'offline';
  }
}

/** What is true of the changes after a trial that came to nothing. */
function rest(s: State, profile: string, { trial }: Texts): string {
  const { count } = pendingOf(s, profile);
  if (count) return trial.stays(count);
  return s.docs[profile]?.future.length ? trial.takenBack : '';
}

export function textOf(s: State, note: Note, t: Texts, keeps: 'service' | 'page' | 'nothing'): string {
  switch (note.is) {
    case 'undone': return t.bar.undone;
    case 'redone': return t.bar.redone;
    case 'dropped': return t.bar.dropped;
    case 'kept': {
      const said = note.asked ? t.trial.kept : numbered(note.keymap).length ? t.trial.safeAgain : t.trial.safePlain(s.status.others);
      return [said, note.lasts ? t.trial.lasts[keeps] : '', note.removed.length ? t.comments.went(note.removed.map((c) => c.text)) : ''].join('');
    }
    case 'back': {
      const stopped = note.before.stopped && s.status.mode === 'paused';
      const file = unreturnedOf(s.docs[note.profile] ?? null) ? t.unreturned.note : '';
      return `${t.trial.ended[note.how === 'kept' ? 'other' : note.how]}${stopped ? t.trial.stoppedAgain : ''}${file}${rest(s, note.profile, t)}`;
    }
    case 'reloaded': return t.trial.reloaded(pendingOf(s, note.profile).count);
    case 'overtaken': return t.elsewhere.overtaken;
    case 'copied': return `${t.script.copied(note.name)}${note.using === null ? '' : t.script.stillUsed(note.using)}`;
    case 'opened': return note.editor ? t.script.opened : t.script.shown;
    case 'saved': return t.record.saved(note.saved.where, note.saved.before);
    case 'erased': return `${t.record.because[s.status.ended ?? 'asked']}${t.record.erased}${note.saved === null ? '' : t.record.fileStays(note.saved.where, note.saved.before)}`;
  }
}

export interface Told {
  text: string;
  bad: boolean;
}

/** What there is to tell now, as far as it is true: a failure first, but it
 * never hides what happened to the rules. */
export function notesOf(s: State, { t, mistake }: Pick<Words, 't' | 'mistake'>, keeps: 'service' | 'page' | 'nothing'): Told[] {
  const { note, failure } = s;
  return [
    ...(failure && matters(s, failure) ? [{ text: failureText(failure, t, mistake), bad: true }] : []),
    ...(note && holds(s, note) ? [{ text: textOf(s, note, t, keeps), bad: false }] : []),
  ];
}

export const beforeOf = (s: State): Before => ({
  profile: s.status.profile,
  keymap: s.status.running?.keymap ?? docOf({ ...s, open: s.status.profile })?.applied ?? null,
  stopped: isStopped(s),
});

/** Nothing works until somebody resumes, or applies something. */
export const isStopped = ({ status: { mode } }: State): boolean => mode === 'paused' || mode === 'emergency' || mode === 'pass_through';
