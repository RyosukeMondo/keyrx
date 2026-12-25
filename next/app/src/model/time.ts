// How long something still goes on, as the screen says it: the last minute in
// seconds, more than that in minutes that have begun.

export type Left = { minutes: number } | { seconds: number };

export const leftOf = (seconds: number): Left => (seconds > 60 ? { minutes: Math.ceil(seconds / 60) } : { seconds: Math.max(0, Math.ceil(seconds)) });

/** Changes when what the screen says changes. */
export const shownLeft = (seconds: number): string => JSON.stringify(leftOf(seconds));

/** Seconds before its end at which a recording offers to go on. */
export const NEAR_END = 180;
