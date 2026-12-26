// What a web view on macOS leaves out about keys: Caps Lock comes down when its
// lamp goes on and up when it goes off, and a key pressed with Command never
// comes up.

export type Move = [code: string, press: boolean];

const isCommand = (code: string) => code === 'MetaLeft' || code === 'MetaRight';

/** The moves of the hand behind one event. `down` is kept between the calls. */
export function movesOnMac(down: Set<string>, code: string, press: boolean): Move[] {
  if (code === 'CapsLock') return [[code, true], [code, false]];
  if (press) {
    down.add(code);
    return [[code, true]];
  }
  // Told already when Command came up.
  if (!down.delete(code)) return [];
  if (!isCommand(code)) return [[code, false]];
  const forgotten = [...down].filter((c) => !/^(Meta|Shift|Control|Alt)/.test(c));
  forgotten.forEach((c) => down.delete(c));
  return [...forgotten.map((c): Move => [c, false]), [code, false]];
}
