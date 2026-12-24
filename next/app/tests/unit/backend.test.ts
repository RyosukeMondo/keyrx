// The same expectations for the engine in the page and for the service.
import { beforeAll, describe, expect, it, vi } from 'vitest';
import { createHost } from '../../src/backend/host.ts';
import { createLab } from '../../src/backend/lab.ts';
import type { Backend, EditableProfile, GoodProfile, Status } from '../../src/backend/types.ts';
import { withRule } from '../../src/model/keymap.ts';
import { engineFromDisk } from './engine.ts';
import { fakeHost } from './fake-host.ts';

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
    const lab = createLab({ trialSeconds: 0.4 });
    return { backend: lab, text: (n) => lab.files.get(n)?.text ?? '', type: (c, p) => lab.typed(c, p), editOutside: (n, t) => lab.editOutside(n, t) };
  },
  host: () => {
    const wire = fakeHost();
    return { backend: createHost(wire, { every: 20 }), text: (n) => wire.files.get(n)?.text ?? '', type: (c, p) => wire.type(c.replace('Key', ''), p), editOutside: wire.save };
  },
};

const caps = { match: '*', when: [], key: 'CapsLock' };
const escape = { do: 'keys' as const, keys: ['Escape'] };

async function good(backend: Backend, name: string): Promise<GoodProfile> {
  const found = await backend.load(name);
  if (!found.good) throw new Error(`${name} has mistakes`);
  return found;
}

function watching(backend: Backend) {
  const seen: Status[] = [];
  backend.watch((s) => seen.push(s));
  return { now: () => seen.at(-1), until: (is: (s: Status) => boolean) => vi.waitFor(() => { const s = seen.at(-1); if (!s || !is(s)) throw new Error(JSON.stringify(s)); return s; }) };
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
    expect((await good(backend, '旅 行-2')).keymap.keyboards).toEqual([{ match: '*', rules: [] }]);
    for (const name of ['', '../x', 'a/b', '.hidden', 'はじめて']) await expect(backend.create(name)).rejects.toThrow();
  });

  it('records nothing until asked, forgets on stop, and names the keys that stay readable', async () => {
    const { backend, type } = setup();
    const status = watching(backend);
    await backend.use('仕事');
    await backend.keep();
    type('KeyF', true);
    type('KeyF', false);
    expect((await status.until((s) => s.mode === 'remapping')).recording).toBeNull();
    await backend.record(true);
    type('KeyF', true);
    type('KeyF', false);
    const { cards, rules } = await backend.recorded('ja');
    expect(cards.map((c) => [c.key, c.kind])).toEqual([['F', 'tap']]);
    expect(rules[cards[0]?.line ?? 0]).toEqual({ match: '*', when: [], key: 'F' });
    expect(await backend.readable()).toEqual(expect.arrayContaining(['F', 'J']));
    expect(await backend.saveRecording()).toContain('keyrx-recording');
    await backend.record(false);
    expect((await status.until((s) => s.recording === null)).recording).toBeNull();
    await backend.record(true);
    expect((await backend.recorded('ja')).cards).toEqual([]);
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

  it('says that something is recorded only while it is, and how many keys', async () => {
    const wire = fakeHost();
    const status = watching(createHost(wire, { every: 20 }));
    expect((await status.until((s) => s.mode === 'remapping')).recording).toBeNull();
    await wire.ask({ ask: 'record', on: true });
    await status.until((s) => s.recording === 0);
    wire.type('A', true);
    await status.until((s) => s.recording === 1);
  });
});

describe('the service while a field of the window listens', () => {
  it('is paused, does not show it as a pause, and goes on afterwards', async () => {
    const wire = fakeHost();
    const backend = createHost(wire, { every: 20 });
    const status = watching(backend);
    await status.until((s) => s.mode === 'remapping');
    expect(await backend.plainKeys(true)).toBe('plain');
    expect(wire.mode()).toBe('paused');
    await new Promise((done) => setTimeout(done, 60));
    expect(status.now()?.mode).toBe('remapping');
    await backend.plainKeys(false);
    expect(wire.mode()).toBe('remapping');
  });

  it('stays paused if the user paused it, and is left alone while recording', async () => {
    const wire = fakeHost();
    const backend = createHost(wire, { every: 20 });
    const status = watching(backend);
    await backend.pause();
    await status.until((s) => s.mode === 'paused');
    await backend.plainKeys(true);
    await backend.plainKeys(false);
    expect(wire.mode()).toBe('paused');
    await backend.resume();
    await backend.record(true);
    await status.until((s) => s.recording !== null);
    expect(await backend.plainKeys(true)).toBe('recording');
    expect(wire.mode()).toBe('remapping');
  });

  it('is told apart from a service that is gone', async () => {
    const wire = fakeHost();
    const status = watching(createHost(wire, { every: 20 }));
    await status.until((s) => s.mode === 'remapping');
    wire.dead = true;
    await status.until((s) => s.mode === 'offline');
    wire.dead = false;
    await status.until((s) => s.mode === 'remapping');
  });
});
