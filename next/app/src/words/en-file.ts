// The same texts in English.
import type { jaFile } from './ja-file.ts';

const s = (n: number, one: string, more = `${one}s`) => `${n} ${n === 1 ? one : more}`;

export const enFile: typeof jaFile = {
  elsewhere: {
    title: 'The file of this profile was changed outside this window',
    changed: 'What changed in the file:',
    sameRules: 'The rules are the same as before (only comments or order changed).',
    kept: (n) => `Your ${s(n, 'change')} in this window ${n === 1 ? 'is' : 'are'} still here.`,
    notTried: 'The rules on trial now do not have it yet.',
    seen: 'All right',
    before: (what) => `before: ${what}`,
    added: (name) => `Rules of its own for “${name}”`,
    removed: (name) => `No more rules of its own for “${name}”`,
    hand: (key, hand) => (hand === null ? `${key}: the usual hand` : `${key}: ${hand} hand`),
    exact: (on) => (on ? 'Each key is sent with exactly its own modifiers (exact_modifiers)' : 'Modifiers are sent as usual'),
    more: (n) => `${s(n, 'more rule')}`,

    conflict: (n) => `The same place changed both here and in the file (${n}). Choose which one counts`,
    here: 'This window',
    file: 'The file',
    takeHere: 'Take this window’s',
    takeFile: 'Take the file’s',
    onlyFile: 'The change made here does not fit into the file as it is now.',
    first: 'First choose above which one counts',
    unknown: (list) => `This key stays, because the file has rules that were not here when you changed it (taking this window’s removes them, too): ${list}`,
    overtaken: 'The file was changed elsewhere just before this, so nothing was applied yet. Look above at what changed, and apply again',
  },

  unreturned: {
    title: 'The keyboard has the settings before, but the file was not put back: the same lines were saved elsewhere during the trial',
    titleComments: 'Comments are still gone from the file',
    rules: 'Not back in the file:',
    comments: 'Comments not back (copy them by hand if you want them):',
    put: 'Put the old ones into this window',
    leave: 'Leave the file as it is',
    read: 'Do without the comments',
    note: ' (on the keyboard only: the file was not put back)',
  },

  comments: {
    goes: (n) => `Applying removes ${s(n, 'line')} of comments from the file`,
    list: 'Comments in the file that go with their rules:',
    line: (line, text) => `line ${line} ${text}`,
    gone: (n) => `Keeping this also removes ${s(n, 'line')} of comments from the file (going back brings them back)`,
    went: (texts) => `. Comments that are gone from the file: ${texts.slice(0, 3).map((text) => `“${text}”`).join(' ')}${texts.length > 3 ? ` and ${texts.length - 3} more` : ''}`,
  },

  failed: {
    lead: 'That did not work: ',
    said: (what) => ` (${what})`,
    because: {
      no_service: 'That did not work, because the keyrx service did not answer',
      busy: 'That did not work, because the keyrx service is busy. Wait a moment and try again',
      files: 'A file could not be read or written',
      bad_profile: 'The profile has mistakes, so it cannot be used',
      no_such_profile: 'There is no file for that profile',
      no_profile: 'No profile is in use yet',
      no_trial: 'The trial was over already',
      not_recording: 'The recording had stopped already',
      other_version: 'This window and the keyrx service are of different versions',
      no_editor: 'No editor was found to open the file',
      open: 'The editor could not be opened',
      not_in_place: 'This change cannot be made without writing other lines of the file anew, so nothing was written. It is still here. You can also change the file in an editor',
      cannot_say: 'A settings file has no words for this change, so nothing was written. It is still here',
      would_not_read: 'With this change the file could not be read any more, so nothing was written. It is still here',
      not_read: 'The file cannot be read as it is now, so nothing was written. The change is still here',
      unfit: 'The file was another one by then, so nothing was written. The change is still here',
    },
  },

  apps: {
    was: (names) => `application not ${names}`,
    wasOne: (names) => `application ${names}`,
    wasUnknown: 'application not known',
    notNow: 'not now',
    unknown: (off) => `It is not known which application is in front. So ${s(off, 'rule')} that name${off === 1 ? 's' : ''} an application ${off === 1 ? 'does' : 'do'} not work now (also those for “any application but …”).`,
    because: { off: 'Why: ', page: 'The page of this demo cannot see other applications.' },
    depends: 'Rules for one application work only while keyrx can tell which one is in front. Once this profile is in use, it says here if it cannot.',
    from: (program) => `The program that tells keyrx which one is in front: ${program}. `,
    inTry: '“Try” always judges as if the application were not known.',
  },
};
