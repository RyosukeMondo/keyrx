import { expect, test } from 'vitest';
import { movesOnMac, type Move } from '../../src/model/mac-events.ts';

const all = (...events: Move[]) => {
  const down = new Set<string>();
  return events.flatMap(([code, press]) => movesOnMac(down, code, press)).map(([code, press]) => `${press ? '+' : '-'}${code}`).join(' ');
};

test('Caps Lock is one press, whether its lamp goes on or off', () => {
  expect(all(['CapsLock', true], ['CapsLock', false])).toBe('+CapsLock -CapsLock +CapsLock -CapsLock');
});

test('keys pressed with Command come up with it, and other modifiers stay', () => {
  expect(all(['ShiftLeft', true], ['MetaLeft', true], ['KeyA', true], ['MetaLeft', false], ['KeyA', false], ['ShiftLeft', false])).toBe('+ShiftLeft +MetaLeft +KeyA -KeyA -MetaLeft -ShiftLeft');
});

test('Command can be down before the field listens', () => {
  expect(all(['KeyC', true], ['MetaLeft', false])).toBe('+KeyC -KeyC -MetaLeft');
});

test('without Command all is as it was', () => {
  expect(all(['KeyA', true], ['KeyA', false])).toBe('+KeyA -KeyA');
});
