// The answers of the real service, written down by the tests of the shell
// (`src-tauri/core/tests/real_service.rs`): the page reads them as they are.
import { readFileSync } from 'node:fs';
import { beforeAll, describe, expect, it, vi } from 'vitest';
import { createHost } from '../../src/backend/host.ts';
import type { Refused, Status } from '../../src/backend/types.ts';
import type { Answer, Ask, Heard } from '../../src/backend/wire.ts';
import { startsOf } from '../../src/typing/log.ts';
import { reasonText } from '../../src/ui/Reason.tsx';
import { createWords } from '../../src/words/words.ts';
import { engineFromDisk } from './engine.ts';
import { fakeHost } from './fake-host.ts';
import { NONE } from './watching.ts';

beforeAll(engineFromDisk);

type Name = 'news' | 'trial' | 'news_on_trial' | 'rules' | 'trial_ended' | 'news_plain_keys' | 'confirm' | 'record_began' | 'record_ended' | 'news_recording' | 'why' | 'why_across' | 'rules_before' | 'rules_after' | 'not_recording' | 'record_refused';
const TOLD = JSON.parse(readFileSync(new URL('./service-answers.json', import.meta.url), 'utf8')) as Record<Name, unknown>;

/** The page with a service that gives the written answers. */
function page() {
  const wire = fakeHost();
  const listeners = new Set<(heard: Heard) => void>();
  const answers: Partial<Record<Ask['ask'], Name>> = { news: 'news', record: 'confirm', why: 'why' };
  const ask = wire.ask;
  wire.onHeard = (tell) => { listeners.add(tell); return () => listeners.delete(tell); };
  wire.ask = (request) => {
    if (request.ask === 'rules_of') {
      const told = (['rules', 'rules_before', 'rules_after'] as const).map((n) => TOLD[n] as Extract<Answer, { is: 'rules' }>);
      return Promise.resolve(told.find((t) => t.fingerprint === request.fingerprint) ?? Promise.reject(TOLD.not_recording as Error));
    }
    const name = answers[request.ask];
    return name ? Promise.resolve(TOLD[name] as Answer) : ask(request);
  };
  const backend = createHost(wire, { every: 20 });
  const seen: Status[] = [];
  backend.watch((s) => seen.push(s));
  const now = () => seen.at(-1);
  const news = (name: Name) => listeners.forEach((tell) => tell({ is: 'news', status: TOLD[name] } as Heard));
  const say = (name: Name) => listeners.forEach((tell) => tell(TOLD[name] as Heard));
  return { backend, now, news, say, wire, answers, until: (so: (s: Status | undefined) => boolean) => vi.waitFor(() => expect(so(now())).toBe(true)) };
}

describe('what the real service answers', () => {
  it('is understood: nothing in use, then rules on trial', async () => {
    const p = page();
    await p.until((s) => s?.mode === 'no_profile');
    p.news('news_on_trial');
    await p.until((s) => s?.running?.trial === true);
    expect(p.now()).toMatchObject({ mode: 'remapping', profile: 'work', recording: null });
    expect(p.now()?.trialLeft).toBeGreaterThan(0);
    expect(p.now()?.running?.keymap.keyboards[0]?.rules.map((r) => r.key).sort()).toEqual(['CapsLock', 'F']);
  });

  it('is understood: a recording with its reasons', async () => {
    const p = page();
    await p.until((s) => s?.mode === 'no_profile');
    // Of another program: then it is told, and nothing of it is read.
    p.news('news_recording');
    await p.until((s) => s?.recordingFor === '/usr/bin/keyrx-app (1)');
    expect(p.now()?.recording).toBeNull();
    await p.backend.record(true);
    p.say('record_began');
    p.news('news_recording');
    await p.until((s) => s?.recording === 1);
    expect(p.now()).toMatchObject({ recordingFor: null, ended: null });
    expect(p.now()?.recordingLeft).toBeGreaterThan(590);
    const [{ cards, keymap } = NONE] = await p.backend.recorded();
    const starts = startsOf(cards);
    const words = createWords('ja', 'jis');
    const said = cards.map((card, id) => reasonText(card.because, { id, card, now: card, keymap, start: starts[id] ?? 0, setting: { profile: 'work', match: null, split: false, changed: false } }, words, 'known'));
    expect(said).toEqual(['ルールどおり: 「Caps を押すと Esc になる」。']);
    p.say('record_ended');
    // At once: the kept keys are gone, and the news come only later.
    expect(p.now()).toMatchObject({ recording: null, ended: 'stopped' });
    p.news('news_on_trial');
    await p.until((s) => s?.recording === null && s.ended === 'stopped');
  });

  it('is understood: a recording across two changes of the rules, each key by its own', async () => {
    const p = page();
    p.answers.why = 'why_across';
    await p.until((s) => s?.mode === 'no_profile');
    await p.backend.record(true);
    p.say('record_began');
    p.news('news_recording');
    await p.until((s) => s?.recording === 4);
    const parts = await p.backend.recorded();
    expect(parts.map((part) => part.cards.map((c) => [c.key, c.sent.join()]))).toEqual([[['CapsLock', 'Escape'], ['A', 'A']], [['CapsLock', 'Tab']], [['CapsLock', 'Escape']]]);
    // One clock for all of them.
    const at = parts.flatMap((part) => part.cards.map((c) => c.pressed));
    expect(at).toEqual([...at].sort((a, b) => a - b));
    expect(parts[0]?.cards[1]).toMatchObject({ released: null });
    expect(parts[0]?.cards[1]?.steps.at(-1)?.said.say).toBe('rules_changed');
  });

  it('is understood: whom a wish for a recording waits for, and why it was refused', async () => {
    const p = page();
    await p.until((s) => s?.mode === 'no_profile');
    await p.backend.record(true);
    expect(p.now()?.refused).toBeNull();
    p.say('record_refused');
    // This one was asked for: nothing to tell.
    expect(p.now()?.refused).toBeNull();
    p.wire.ask = () => Promise.reject(TOLD.not_recording as Error);
    // It ended while its keys were asked for: there are none, and no failure.
    expect(await p.backend.recorded()).toEqual([]);
    await p.backend.record(true);
    expect(['no_keyboard', 'unknown'] satisfies Refused[]).toContain(p.now()?.refused);
  });
});
