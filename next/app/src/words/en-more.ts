// The same texts in English.
import type { jaMore } from './ja-more.ts';

export const enMore: typeof jaMore = {
  demo: {
    title: 'This is a demo',
    points: [
      'It changes no real keyboard. The rules you make work in this page only.',
      'The files are made up, too. Opening the page again brings the first ones back.',
      'A recording has only the keys typed in this page.',
      '“Open the file” only shows it: there is no editor here.',
      'The keys for an emergency do nothing here.',
    ],
  },

  record: {
    off: 'Recording: off',
    start: 'Start recording',
    on: 'Recording',
    onNote: (n) => `What you type is kept in this computer’s memory only (${n} keys)`,
    stop: 'Stop and erase',
    save: 'Save to a file…',
    lead: 'To answer “why did that key come out wrong?”, keyrx remembers the keys you type from now on.',
    facts: [
      ['What', 'Which key, when it went down and when it came up. Letters too, and keys typed in other programs.'],
      ['Where', 'Only in the memory of this computer. It is not written to a file or sent anywhere. Only “Save to a file” makes a file.'],
      ['How long', 'About the latest 2 minutes. Older keys are erased as you type.'],
      ['How to erase it', '“Stop and erase” or the Pause key on the keyboard erases all of it at once. So does closing this window, and pausing keyrx.'],
    ],
    warning: 'A password is remembered like any other text. Stop before you type one.',
    demo: 'In this demo, only keys typed in this page are remembered.',
    startTitle: 'Start recording what you type',
    next: 'Next, you will be asked to hold two keys on your keyboard together, to make sure that it is you who starts this.',
    holdTitle: 'Confirm on your keyboard',
    hold: (keys, seconds) => `Hold ${keys.join(' and ')} on your keyboard together for ${seconds} second${seconds === 1 ? '' : 's'}. This window closes when recording begins.`,
    holdWhy: 'This makes sure that the person at the keyboard starts the recording. Without it, another program could start one without you knowing.',
    holdLeft: (n) => `Waiting ${n} more seconds. If the keys are not held by then, nothing is recorded.`,
    holdCancel: 'On the keyboard, Esc cancels.',
    unconfirmed: 'The two keys were not held, so nothing is being recorded.',
    saveTitle: 'Save the recording to a file',
    saveLead: 'The names of the keys are hidden, so that the file does not show what you typed. Only these keys keep their names (they are needed to see how the rules worked).',
    saveNoLetters: 'The names of all keys are hidden, so that the file does not show what you typed.',
    saveHand: 'Of a hidden key, the file still says which hand it belongs to (because a rule asks for “the other hand”).',
    saveRhythm: 'The file does say when each key was typed (your rhythm). Sometimes that is enough to guess the text.',
    agree: (keys) => `${keys} may keep their names`,
    saveButton: 'Save',
    saved: (where) => `Saved: ${where}`,
    nothing: 'No key has been recorded yet.',
    middle: 'Recording began while a key was down, so reasons may be wrong until that key was released.',
  },

  profiles: {
    title: 'Choose a profile',
    lead: 'Choosing shows what is in it. It is used once you press “Switch to this profile”.',
    inUse: 'in use',
    script: 'script',
    changed: 'changed',
    broken: 'needs mending',
    fresh: 'Make a new profile',
    freshName: 'Name',
    freshMake: 'Make',
    badName: 'Use letters, digits, “-”, “_” and spaces, and a name that is not taken.',
  },

  keyboards: {
    title: 'Whose keys are these',
    every: 'All keyboards',
    rest: 'All other keyboards',
    only: (name) => `Only “${name}”`,
    rules: (n) => (n === 1 ? '1 rule' : `${n} rules`),
    connected: 'Connected keyboards',
    uses: (block) => `uses the rules for: ${block}`,
    none: 'No keyboard is connected.',
    own: 'Rules of its own for this keyboard',
    copies: (from) => `Starts with a copy of the rules for: ${from}`,
    noneFits: 'No rules are for it. Every key is as printed',
    dropOwn: 'No more rules of its own',
    notTaken: 'keyrx does not use this keyboard',
  },

  script: {
    readOnly: (file) => `The script “${file}” makes this profile. You can look at it here but not change it.`,
    open: (line) => `Open the script at line ${line}`,
    openFile: 'Open the script',
    where: (file, line) => (file ? `${file}, line ${line}` : `line ${line}`),
    shown: 'This is a demo, so you only see what is in the file',
    opened: 'Opened in your editor. Once you save it, it is read again here',
    copy: 'Make an editable copy (TOML)…',
    copyTitle: 'Make an editable copy',
    copyLead: (from, to) => `Copies what “${from}” results in to a new profile “${to}” that you can change here.`,
    copyPoints: [
      'Loops and variables are written out, one line for each result.',
      'The two files no longer follow each other: mending the script does not change the copy.',
      'The script stays in use. To use the copy, switch to it later.',
    ],
    copyMake: 'Make the copy',
    copied: (name) => `Made “${name}”. The profile in use is still the same`,
  },

  problems: {
    title: (n) => (n === 1 ? 'This profile has 1 mistake and cannot be used' : `This profile has ${n} mistakes and cannot be used`),
    before: 'Until they are mended, the keyboard goes on as it is.',
    where: (file, line) => (line ? `${file}, line ${line}` : file),
    open: 'Open in the editor',
    notes: 'Worth a look',
    failed: 'That did not work',
  },

  demoEditor: (file) => `${file} (demo: only to look at)`,

  look: { title: 'Display', language: 'Language', theme: 'Brightness', auto: 'Like the computer', light: 'Light', dark: 'Dark', layout: 'Picture of the keyboard', jis: 'Japanese (JIS)', us: 'English (US)' },

  foot: {
    trouble: 'In trouble',
    emergency: (combo, single) => `${combo} together, or ${single} alone for 3 s, brings the plain keyboard back`,
    demo: 'not in this demo',
  },
};
