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
  const wasDown = down.delete(code);
  // Else it was told already when Command came up.
  if (!isCommand(code)) return wasDown ? [[code, false]] : [];
  const forgotten = [...down].filter((c) => !/^(Meta|Shift|Control|Alt)/.test(c));
  forgotten.forEach((c) => down.delete(c));
  return [...forgotten.map((c): Move => [c, false]), [code, false]];
}
