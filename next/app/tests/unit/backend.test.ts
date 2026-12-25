// The same expectations for the engine in the page and for the service.
import { beforeAll, describe, expect, it, vi } from 'vitest';
import { createHost } from '../../src/backend/host.ts';
import { createLab } from '../../src/backend/lab.ts';
import type { Backend, EditableProfile, GoodProfile, Refused, Status } from '../../src/backend/types.ts';
import { addressAt, numbered, withRule } from '../../src/model/keymap.ts';
import { engineFromDisk, runScript } from './engine.ts';
import { fakeHost, type FakeHost } from './fake-host.ts';

beforeAll(engineFromDisk);

interface Setup {
  backend: Backend;
  /** The text of a file, as it is on disk. */
  text: (name: string) => string;
  type: (code: string, press: boolean) => void;
  editOutside: (name: string, text: string) => void;
}

const SETUPS: Record<string, () => Setup> = {
  lab: () => {
    const lab = createLab({ runScript, trialSeconds: 0.4, confirm: { hold: 10, wait: 2000 } });
    return { backend: lab, text: (n) => lab.files.get(n)?.text ?? '', type: (c, p) => lab.typed(c, p), editOutside: (n, t) => lab.editOutside(n, t) };
  },
  host: () => {
    const wire = fakeHost();
    return { backend: createHost(wire, { every: 20 }), text: (n) => wire.files.get(n)?.text ?? '', type: (c, p) => wire.type(c.replace('Key', ''), p), editOutside: wire.save };
  },
};

const caps = { match: '*', when: [], key: 'CapsLock', with: [] };
const escape = { do: 'keys' as const, keys: ['Escape'] };

async function good(backend: Backend, name: string): Promise<GoodProfile> {
  const found = await backend.load(name);
  if (!found.good) throw new Error(`${name} has mistakes`);
  return found;
}

function watching(backend: Backend) {
  const seen: Status[] = [];
  backend.watch((s) => seen.push(s));
  return { seen, now: () => seen.at(-1), until: (is: (s: Status) => boolean) => vi.waitFor(() => { const s = seen.at(-1); if (!s || !is(s)) throw new Error(JSON.stringify(s)); return s; }) };
}

/** Asks for a recording and holds the keys if that is wanted. */
async function startRecording({ backend, type }: Pick<Setup, 'backend' | 'type'>, status: ReturnType<typeof watching>) {
  await backend.record(true);
  expect((await status.until((s) => s.confirming !== null)).confirming).toMatchObject({ keys: ['Enter', 'Space'] });
  const keys = ['Enter', 'Space'];
  keys.forEach((k) => type(k, true));
  await status.until((s) => s.recording !== null);
  keys.forEach((k) => type(k, false));
}

describe.each(Object.keys(SETUPS))('the backend %s', (kind) => {
  const setup = () => (SETUPS[kind] as () => Setup)();

  it('lists profiles, one in use, scripts named as such', async () => {
    const { backend } = setup();
    const all = await backend.profiles();
    expect(all.filter((p) => p.inUse).map((p) => p.name)).toEqual(['はじめて']);
    expect(all.find((p) => p.name === 'vim')?.form).toBe('script');
  });

  it('loads rules with their lines, and says every mistake with file and line', async () => {
    const { backend } = setup();
    const work = await good(backend, '仕事');
    expect(work.places[0]).toEqual({ file: '仕事.toml', line: 8 });
    expect(work.handWritten).toBe(true);
    const bad = await backend.load('書きかけ');
    expect(bad.good).toBe(false);
    if (!bad.good) expect(bad.problems.map((p) => p.place)).toEqual([{ file: '書きかけ.toml', line: 7 }, { file: '書きかけ.toml', line: 8 }]);
  });

  it('runs a script, knows the line of each rule and copies it as a settings file', async () => {
    const { backend, text } = setup();
    const vim = await good(backend, 'vim');
    const rules = numbered(vim.keymap);
    const lineOf = (key: string) => vim.places[rules.findIndex((r) => r.key === key)];
    expect([lineOf('CapsLock'), lineOf('H'), lineOf('L'), lineOf('D')]).toEqual([7, 14, 14, 17].map((line) => ({ file: 'vim.rhai', line })));
    const copy = await backend.copyOfScript('vim', 'mine');
    expect(copy).toEqual({ name: 'mine', form: 'toml' });
    expect(text('mine')).toMatch(/^# Made from the script/);
    expect(numbered((await good(backend, 'mine')).keymap)).toHaveLength(rules.length);
    await expect(backend.copyOfScript('vim', '仕事')).rejects.toThrow();
  });

  it('says where a script is wrong', async () => {
    const { backend, editOutside } = setup();
    editOutside('vim', 'device_start("*");\nmap("CapsLok", "VK_Escape");\ndevice_end();\n');
    const bad = await backend.load('vim');
    expect(bad).toMatchObject({ good: false, problems: [{ place: { file: 'vim.rhai', line: 2 }, message: expect.stringContaining('did you mean "CapsLock"') as string }] });
    await expect(backend.copyOfScript('vim', 'mine')).rejects.toThrow();
  });

  it('puts changes on trial and keeps them when told so', async () => {
    const { backend, text } = setup();
    const status = watching(backend);
    const { keymap } = await good(backend, 'はじめて');
    const trial = await backend.apply({ name: 'はじめて', form: 'toml' }, withRule(keymap, caps, escape));
    expect((await status.until((s) => s.trialLeft !== null)).trialLeft).toBeLessThanOrEqual(trial.seconds);
    await backend.keep();
    expect(await trial.ended).toBe('kept');
    await status.until((s) => s.trialLeft === null);
    expect(text('はじめて')).toContain('CapsLock = "Escape"');
  });

  it('puts the file and the profile back when nobody keeps them', async () => {
    const { backend, text } = setup();
    const before = text('仕事');
    const { keymap } = await good(backend, '仕事');
    const trial = await backend.apply({ name: '仕事', form: 'toml' }, withRule(keymap, caps, escape));
    expect(text('仕事')).not.toBe(before);
    expect(await trial.ended).toBe('time');
    expect(text('仕事')).toBe(before);
    expect((await backend.profiles()).find((p) => p.inUse)?.name).toBe('はじめて');
  });

  it('takes the end of the first trial not for the end of the second', async () => {
    const { backend } = setup();
    const first = await backend.use('仕事');
    const second = await backend.use('vim');
    expect(await first.ended).toBe('other');
    await backend.keep();
    expect(await second.ended).toBe('kept');
  });

  it('goes back at once when asked', async () => {
    const { backend } = setup();
    const trial = await backend.use('仕事');
    await backend.back();
    expect(await trial.ended).toBe('asked');
  });

  it('refuses a profile with mistakes and changes nothing', async () => {
    const { backend } = setup();
    await expect(backend.use('書きかけ')).rejects.toMatchObject({ problems: [{ place: { line: 7 } }, { place: { line: 8 } }] });
    expect((await backend.profiles()).find((p) => p.inUse)?.name).toBe('はじめて');
  });

  it('never writes a script, whatever it is told', async () => {
    const { backend, text } = setup();
    const before = text('vim');
    const { keymap } = await good(backend, 'はじめて');
    const forged = [{ name: 'vim', form: 'script' } as unknown as EditableProfile, { name: 'vim', form: 'toml' } as const];
    for (const profile of forged) await expect(backend.apply(profile, keymap)).rejects.toThrow();
    await expect(backend.create('vim')).rejects.toThrow();
    expect(text('vim')).toBe(before);
  });

  it('makes profiles with plain names only', async () => {
    const { backend } = setup();
    expect(await backend.create('旅 行-2')).toEqual({ name: '旅 行-2', form: 'toml' });
    expect((await good(backend, '旅 行-2')).keymap.keyboards).toEqual([{ match: '*', rules: [], chord_within: 50, hands: [] }]);
    for (const name of ['', '../x', 'a/b', '.hidden', 'はじめて']) await expect(backend.create(name)).rejects.toThrow();
  });

  it('records nothing until asked, forgets on stop, and names the keys that stay readable', async () => {
    const all = setup();
    const { backend, type } = all;
    const status = watching(backend);
    await backend.use('仕事');
    await backend.keep();
    type('KeyF', true);
    type('KeyF', false);
    expect((await status.until((s) => s.mode === 'remapping')).recording).toBeNull();
    await startRecording(all, status);
    type('KeyF', true);
    type('KeyF', false);
    const { cards, keymap } = await backend.recorded();
    expect(cards.map((c) => [c.key, c.kind])).toEqual([['F', 'tap']]);
    expect(addressAt(keymap, cards[0]?.rule ?? null)).toEqual({ match: '*', when: [], key: 'F', with: [] });
    expect(await backend.readable()).toEqual(expect.arrayContaining(['F', 'J']));
    expect(await backend.saveRecording()).toContain('keyrx-recording');
    await backend.record(false);
    expect((await status.until((s) => s.recording === null)).recording).toBeNull();
    await startRecording(all, status);
    expect((await backend.recorded()).cards).toEqual([]);
  });

  it('pauses and goes on', async () => {
    const { backend } = setup();
    const status = watching(backend);
    await backend.pause();
    await status.until((s) => s.mode === 'paused');
    await backend.resume();
    await status.until((s) => s.mode === 'remapping');
  });

  it('tells when a file was saved elsewhere', async () => {
    const { backend, editOutside } = setup();
    const told: string[] = [];
    backend.watchFiles((name) => told.push(name));
    editOutside('仕事', 'version = 1\n[[keyboard]]\n[keyboard.keys]\nA = "B"\n');
    expect(told).toEqual(['仕事']);
    expect((await good(backend, '仕事')).keymap.keyboards[0]?.rules).toHaveLength(1);
  });
});

describe('the way to the service', () => {
  it('is not even asked to write a script', async () => {
    const wire = fakeHost();
    const backend = createHost(wire);
    const { keymap } = await good(backend, 'はじめて');
    await expect(backend.apply({ name: 'vim', form: 'script' } as unknown as EditableProfile, keymap)).rejects.toThrow('never writes');
    expect(wire.written).toEqual([]);
  });

  it('says that something is recorded only while it is, and how many keys, whoever began it', async () => {
    const wire = fakeHost();
    const all = { backend: createHost(wire, { every: 20 }), type: wire.type };
    const status = watching(all.backend);
    expect((await status.until((s) => s.mode === 'remapping')).recording).toBeNull();
    // Another program asked: these keys are not the business of this window.
    await wire.ask({ ask: 'record', on: true });
    wire.type('Enter', true);
    wire.type('Space', true);
    await status.until((s) => s.recording === 0);
    expect(status.seen.every((s) => s.confirming === null)).toBe(true);
    wire.type('A', true);
    await status.until((s) => s.recording === 1);
  });

  it('is asked only when there are news, but for a recording', async () => {
    const wire = fakeHost();
    const status = watching(createHost(wire, { every: 20 }));
    await status.until((s) => s.running !== null);
    const before = wire.asked.length;
    await new Promise((done) => setTimeout(done, 150));
    expect(wire.asked.slice(before)).toEqual([]);
  });
});

describe('a recording in the service', () => {
  it('is asked for once for each time that the screen draws it', async () => {
    const wire = fakeHost();
    const all = { backend: createHost(wire, { every: 20 }), type: wire.type };
    const status = watching(all.backend);
    let drawn = 0;
    all.backend.watch((s) => {
      if (s.recording === null) return;
      drawn += 1;
      void all.backend.recorded();
    });
    await status.until((s) => s.running !== null);
    await startRecording(all, status);
    await vi.waitFor(() => expect(drawn).toBeGreaterThan(8));
    expect(wire.asked.filter((a) => a.ask === 'why').length).toBeLessThan(drawn + 4);
  });
});

describe('the rules that run in the service', () => {
  const press = (wire: FakeHost, key: string) => { wire.type(key, true); wire.type(key, false); };

  it('are those it names, whatever the file says by now', async () => {
    const wire = fakeHost('仕事');
    const status = watching(createHost(wire, { every: 20 }));
    const { running } = await status.until((s) => s.running !== null);
    wire.save('仕事', 'version = 1\n[[keyboard]]\n[keyboard.keys]\nA = "B"\n');
    wire.other(true);
    expect((await status.until((s) => s.mode === 'plain_keys')).running).toBeNull();
    wire.other(false);
    expect((await status.until((s) => s.running !== null)).running).toEqual(running);
  });

  it('give each recorded key its rule, also in a script with loops', async () => {
    const wire = fakeHost();
    const backend = createHost(wire, { every: 20 });
    const status = watching(backend);
    await backend.use('vim');
    await startRecording({ backend, type: wire.type }, status);
    wire.type('Space', true);
    await new Promise((done) => setTimeout(done, 250));
    press(wire, 'H');
    press(wire, 'L');
    wire.type('Space', false);
    press(wire, 'X');
    const { cards, keymap } = await backend.recorded();
    // H and L are in one line of the script.
    expect(cards.map((c) => [c.key, addressAt(keymap, c.rule)?.key, c.sent.join()])).toEqual([['Space', 'Space', ''], ['H', 'H', 'Left'], ['L', 'L', 'Right'], ['X', undefined, 'X']]);
  });
});

describe('a recording that does not begin', () => {
  it.each<[Refused, (wire: FakeHost) => void]>([
    ['busy', (w) => { w.busy = true; }],
    ['away', (w) => { w.session = 'away'; }],
    ['unknown', (w) => { w.session = 'unknown'; }],
  ])('says at once why: %s', async (why, set) => {
    const wire = fakeHost();
    set(wire);
    const backend = createHost(wire, { every: 20 });
    const status = watching(backend);
    await status.until((s) => s.running !== null);
    await backend.record(true);
    expect(status.now()).toMatchObject({ refused: why, confirming: null, recording: null });
  });

  it('says why the service gave up waiting, but not to who cancelled', async () => {
    const wire = fakeHost();
    const backend = createHost(wire, { every: 20 });
    const status = watching(backend);
    await status.until((s) => s.running !== null);
    await backend.record(true);
    await status.until((s) => s.confirming !== null);
    await wire.ask({ ask: 'pause' });
    expect(await status.until((s) => s.mode === 'paused')).toMatchObject({ refused: 'stopped', confirming: null });
    await backend.resume();
    await status.until((s) => s.mode === 'remapping');
    await backend.record(true);
    await status.until((s) => s.confirming !== null);
    await backend.record(false);
    expect(await status.until((s) => s.confirming === null)).toMatchObject({ refused: null });
  });
});

describe('the service while a field of the window listens', () => {
  it('rests, does not show it, and goes on afterwards', async () => {
    const wire = fakeHost();
    const backend = createHost(wire, { every: 20 });
    const status = watching(backend);
    const { running } = await status.until((s) => s.running !== null);
    await backend.plainKeys(true);
    expect(wire.mode()).toBe('plain_keys');
    await new Promise((done) => setTimeout(done, 60));
    expect(status.now()).toMatchObject({ mode: 'remapping', running });
    await backend.plainKeys(false);
    expect(wire.mode()).toBe('remapping');
    await new Promise((done) => setTimeout(done, 60));
    // Never for a moment did it look like the wish of another program.
    expect(status.seen.map((s) => s.mode)).not.toContain('plain_keys');
  });

  it('is asked for plain keys again and again, and no longer afterwards', async () => {
    vi.useFakeTimers();
    try {
      const wire = fakeHost();
      const backend = createHost(wire, { every: 100 });
      const stop = backend.watch(() => {});
      await vi.advanceTimersByTimeAsync(50);
      await backend.plainKeys(true);
      await vi.advanceTimersByTimeAsync(5000);
      // The shell gives up after 6 seconds of silence.
      expect(wire.wished).toBe(3);
      await backend.plainKeys(false);
      await vi.advanceTimersByTimeAsync(5000);
      expect(wire.wished).toBe(3);
      stop();
    } finally {
      vi.useRealTimers();
    }
  });

  it('stays paused if the user paused it', async () => {
    const wire = fakeHost();
    const backend = createHost(wire, { every: 20 });
    const status = watching(backend);
    await status.until((s) => s.running !== null);
    await backend.pause();
    await status.until((s) => s.mode === 'paused');
    await backend.plainKeys(true);
    await backend.plainKeys(false);
    expect(wire.mode()).toBe('paused');
  });

  it('goes on with a trial and a recording, without the keys of the field', async () => {
    const wire = fakeHost('はじめて', 5);
    const all = { backend: createHost(wire, { every: 20 }), type: wire.type };
    const status = watching(all.backend);
    await status.until((s) => s.running !== null);
    await startRecording(all, status);
    await all.backend.use('仕事');
    await status.until((s) => s.running?.trial === true);
    await all.backend.plainKeys(true);
    wire.type('A', true);
    wire.type('A', false);
    await all.backend.plainKeys(false);
    wire.type('B', true);
    expect(await status.until((s) => s.recording === 1)).toMatchObject({ running: { profile: '仕事', trial: true } });
  });

  it('says that another program wants the keys', async () => {
    const wire = fakeHost();
    const status = watching(createHost(wire, { every: 20 }));
    await status.until((s) => s.running !== null);
    wire.other(true);
    expect(await status.until((s) => s.mode === 'plain_keys')).toMatchObject({ running: null });
  });

  it('is told apart from a service that is gone', async () => {
    const wire = fakeHost();
    const status = watching(createHost(wire, { every: 20 }));
    await status.until((s) => s.mode === 'remapping');
    wire.die();
    await status.until((s) => s.mode === 'offline');
    wire.live();
    await status.until((s) => s.mode === 'remapping');
  });
});
