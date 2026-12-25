// "You nearly had it": what is offered after a try, what each way changes, and
// what it costs. Every price is asked of the engine itself.
import { beforeAll, beforeEach, describe, expect, it } from 'vitest';
import { createLab } from '../../src/backend/lab.ts';
import { actionAt } from '../../src/store/state.ts';
import { keyOffer } from '../../src/store/offers.ts';
import { createStore, type Store } from '../../src/store/store.ts';
import { withSetting, type Setting, type TapHold } from '../../src/typing/advice.ts';
import { handClock } from './clock.ts';
import { engineFromDisk, runScript } from './engine.ts';
import { screenOf } from './spoken.ts';

beforeAll(engineFromDisk);

let store: Store;
let pass: (ms: number) => void;

beforeEach(async () => {
  const hand = handClock();
  pass = hand.pass;
  store = createStore({ backend: createLab({ runScript }), prefs: { language: 'ja', theme: 'auto', layout: 'jis' }, clock: hand.clock });
  await store.start();
  // Space: tap = space, hold = its own keys, with H = Left and S = Tab.
  store.hear('Space', []);
  store.kind('tap_hold');
  store.switchTo();
  for (const key of ['H', 'Left', 'S', 'Tab']) store.hear(key, []);
});

const rule = () => actionAt(store.get(), 'Space', []) as TapHold;
const sent = (which: 'card' | 'now' = 'now') => store.get().entries.flatMap((e) => e[which].sent);
const offer = () => keyOffer(store.get().offer);
const ways = () => offer()?.ways.map(({ set }) => (set.is === 'typing' ? set.typing : `${set.is} ${set.ms}`));

/** Goes on with the rule changed like this. */
function setting(change: Partial<TapHold>) {
  store.look([]);
  store.select('Space');
  if (change.typing) store.fill('typing', { typing: change.typing });
  if (change.after !== undefined) store.fill('after', { ms: change.after });
  if (change.pause !== undefined) store.fill('pause', { ms: change.pause });
  expect(rule()).toMatchObject(change);
}

function take(is: string) {
  const [now, way] = [offer(), offer()?.ways.find(({ set }) => (set.is === 'typing' ? set.typing : set.is) === is)];
  if (!now || !way) throw new Error(`no ${is} in ${String(ways())}`);
  store.acceptOffer(now, way.set);
  return way;
}

/** Keys that go down and up at these times. */
function play(...steps: [ms: number, key: string, down: boolean][]) {
  let at = 0;
  for (const [ms, key, down] of steps) {
    pass(ms - at);
    at = ms;
    store.tryKey(key, down);
  }
  pass(600);
}

/** Space down, H down, Space up, H up. */
const roll = (ms: number) => play([0, 'Space', true], [50, 'H', true], [ms, 'Space', false], [ms + 10, 'H', false]);
/** "go home", with the space bar down that long; H is let go of before it. */
const goHome = (space: number) => play(
  [0, 'G', true], [60, 'G', false], [130, 'O', true], [190, 'O', false],
  [260, 'Space', true], [320, 'H', true], [260 + space - 20, 'H', false], [260 + space, 'Space', false],
  [500, 'O', true], [560, 'O', false],
);

describe('after a tap', () => {
  it('a quick roll can be a hold: by the limit, and what happened is kept', () => {
    roll(155);
    expect(sent()).toEqual(['Space', 'H']);
    expect(offer()).toMatchObject({ key: 'Space', held: 155, want: 'hold', ways: [{ set: { is: 'after', ms: 130 }, effect: { was: ['Space', 'H'], then: ['Left'] }, others: [] }] });
    take('after');
    expect(rule()).toMatchObject({ after: 130 });
    expect(sent('card')).toEqual(['Space', 'H']);
    expect(sent()).toEqual(['Left']);
  });

  it('says which other tries it would change, and to what', () => {
    roll(155);
    take('after');
    play([0, 'Space', true], [150, 'Space', false]);
    expect(offer()).toMatchObject({ want: 'tap', held: 150 });
    expect(offer()?.ways.find(({ set }) => set.is === 'after')).toMatchObject({
      effect: { was: [], then: ['Space'] }, others: [{ held: 155, was: ['Left'], then: ['Space', 'H'] }],
    });
  });

  it('would rather leave little room than change another try', () => {
    play([0, 'Space', true], [142, 'Space', false]);
    roll(155);
    // 130 would take away the space that was typed with 142 ms.
    expect(offer()).toMatchObject({ want: 'hold', ways: [{ set: { is: 'after', ms: 150 }, others: [] }] });
  });

  it('another key typed meanwhile can decide, however quick it was', () => {
    setting({ typing: 'ignored' });
    play([0, 'Space', true], [30, 'H', true], [60, 'H', false], [90, 'Space', false]);
    expect(sent()).toEqual(['Space', 'H']);
    expect(ways()).toEqual(['decides', 'other_hand']);
    take('decides');
    expect(sent()).toEqual(['Left']);
  });

  it('nothing is offered after text that was typed as it should be', () => {
    setting({ typing: 'ignored' });
    for (const space of [100, 122, 164, 190]) {
      goHome(space);
      expect(sent()).toEqual(['G', 'O', 'Space', 'H', 'O']);
      expect(offer(), `${space}`).toBeNull();
      store.forget();
    }
  });
});

describe('after a hold that came of itself', () => {
  it('in quick text: a pause, the time alone, a longer limit or the other hand, each with what it gives', () => {
    goHome(120);
    expect(sent()).toEqual(['G', 'O', 'Left', 'O']);
    expect(offer()).toMatchObject({ want: 'tap', held: 120 });
    expect(ways()).toEqual(['pause 150', 'ignored']);
    for (const { effect, others } of offer()?.ways ?? []) expect([effect.then, others]).toEqual([['Space', 'H'], []]);
    take('pause');
    expect(rule()).toMatchObject({ pause: 150 });
    expect(sent()).toEqual(['G', 'O', 'Space', 'H', 'O']);
    expect(offer()).toBeNull();
  });

  it('by the time: a longer limit is among them, the time alone is not', () => {
    setting({ typing: 'ignored' });
    goHome(230);
    expect(sent()).toEqual(['G', 'O', 'Left', 'O']);
    expect(ways()).toEqual(['pause 150', 'after 250']);
    take('after');
    expect(sent()).toEqual(['G', 'O', 'Space', 'H', 'O']);
  });

  it('a key of the same hand: the other hand helps', () => {
    setting({ typing: 'ignored' });
    store.forget();
    // Space is of both hands, so the rule is asked of F.
    store.select('F');
    store.kind('tap_hold');
    store.fill('hold', { keys: ['LCtrl'] });
    play([0, 'E', true], [50, 'E', false], [100, 'F', true], [160, 'D', true], [220, 'D', false], [240, 'F', false]);
    expect(offer()).toMatchObject({ key: 'F', want: 'tap' });
    expect(ways()).toEqual(['pause 150', 'other_hand', 'ignored']);
  });

  it('alone, with another key in it: only one much shorter than the limit was perhaps a roll', () => {
    play([0, 'Space', true], [30, 'H', true], [60, 'H', false], [90, 'Space', false]);
    expect(sent()).toEqual(['Left']);
    expect(offer()).toMatchObject({ want: 'tap', held: 90 });
    store.forget();
    play([0, 'Space', true], [50, 'H', true], [90, 'H', false], [150, 'Space', false]);
    expect(sent()).toEqual(['Left']);
    expect(offer()).toBeNull();
  });

  it('a hold on purpose is left alone', () => {
    play([0, 'Space', true], [300, 'H', true], [350, 'H', false], [500, 'Space', false]);
    expect(sent()).toEqual(['Left']);
    expect(offer()).toBeNull();
  });
});

describe('the prices are true', () => {
  /** What one typing gives with a setting. */
  const gives = (action: Partial<TapHold>, set: Setting, ...steps: Parameters<typeof play>) => {
    setting({ typing: 'decides', after: 200, pause: 0, ...action });
    const now = withSetting(rule(), set);
    setting(now);
    store.forget();
    play(...steps);
    return sent();
  };
  const alone = (ms: number): Parameters<typeof play> => [[0, 'Space', true], [ms, 'Space', false]];
  const typed = (key: string, at: number, until: number): Parameters<typeof play> => [[0, 'Space', true], [at, key, true], [at + 20, key, false], [until, 'Space', false]];

  it('a limit: the key alone is a hold after it, and not before', () => {
    expect(gives({}, { is: 'after', ms: 130 }, ...alone(120))).toEqual(['Space']);
    expect(gives({}, { is: 'after', ms: 130 }, ...alone(140))).toEqual([]);
  });

  it('a pause: a tap soon after another key, even if it is held', () => {
    const later = (ms: number): Parameters<typeof play> => [[0, 'G', true], [20, 'G', false], [ms, 'Space', true], [ms + 400, 'Space', false]];
    expect(gives({}, { is: 'pause', ms: 150 }, ...later(140))).toEqual(['G', 'Space']);
    expect(gives({}, { is: 'pause', ms: 150 }, ...later(160))).toEqual(['G']);
  });

  it('only the time: another key makes no hold before it', () => {
    expect(gives({}, { is: 'typing', typing: 'ignored' }, ...typed('H', 100, 190))).toEqual(['Space', 'H']);
    expect(gives({}, { is: 'typing', typing: 'ignored' }, ...typed('H', 210, 300))).toEqual(['Left']);
  });

  it('the other hand: a key of the same one makes it a tap before the limit, and none after it', () => {
    store.look([]);
    store.select('F');
    store.kind('tap_hold');
    store.fill('hold', { keys: ['LCtrl'] });
    store.fill('typing', { typing: 'other_hand' });
    const kindAfter = (key: string, at: number) => {
      store.forget();
      play([0, 'F', true], [at, key, true], [at + 20, key, false], [at + 60, 'F', false]);
      return store.get().entries[0]?.now.kind;
    };
    expect([kindAfter('D', 100), kindAfter('J', 100), kindAfter('D', 210)]).toEqual(['tap', 'hold', 'hold']);
  });

  it('another key decides: at once', () => {
    expect(gives({ typing: 'ignored' }, { is: 'typing', typing: 'decides' }, ...typed('H', 10, 40))).toEqual(['Left']);
  });
});

it('the screen says what each way costs, before its button', () => {
  goHome(120);
  const html = screenOf(store).html.split('class="offer"')[1] ?? '';
  expect(html).toContain('Space を 120 ミリ秒押し、「押し続け」になりました。「軽く」のつもりなら、どれか1つを変えられます');
  expect(html.match(/その代わり/g)).toHaveLength(offer()?.ways.length ?? 0);
  expect(html).toContain('前のキーから 150 ミリ秒以内に押した Space は、わざと押し続けても「軽く」です');
  expect(html).toContain('Space を押して 200 ミリ秒たつまでは、別のキーを打っても「押し続け」になりません');
});
