// What really happened to each key when it was typed. The engine judges the
// whole recording again after every change, so the first verdict is kept here.
export function createLog() {
  const kept = new Map();
  let names = {};
  return {
    /** Keeps each card that is complete, with the settings it happened under. */
    see(cards, config, owners) {
      names = owners;
      cards.forEach((card, id) => {
        if (kept.has(id) || card.released === null || card.kind === 'undecided') return;
        kept.set(id, { card, owners: { ...owners }, holdsLayer: Boolean(config.base[card.key]?.holdLayer) });
      });
    },
    /** `card` is what happened; `now` is the same key under today's settings. */
    entries(cards) {
      return cards.map((now, id) => ({ now, ...(kept.get(id) ?? { card: now, owners: names, holdsLayer: false }) }));
    },
    clear: () => kept.clear(),
  };
}
