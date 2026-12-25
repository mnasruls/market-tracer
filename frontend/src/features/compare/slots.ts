export const MAX_ASSETS = 4;
export const DEFAULT_SLOTS = ["BTC", "XAU", "NVDA"];

/**
 * Each asset holds a slot, and the slot decides its color. Removing one leaves
 * its slot empty, so the others keep their colors. An empty slot is "".
 */
export function parseSlots(text: string | null, known: string[]): string[] {
  const wanted = text === null ? DEFAULT_SLOTS : text.split(",");
  return wanted
    .slice(0, MAX_ASSETS)
    .map((symbol, index) =>
      known.includes(symbol) && wanted.indexOf(symbol) === index ? symbol : "",
    );
}

export function toggleSlot(slots: string[], symbol: string): string[] {
  if (slots.includes(symbol)) return slots.map((slot) => (slot === symbol ? "" : slot));
  const free = slots.indexOf("");
  if (free >= 0) return slots.with(free, symbol);
  return slots.length < MAX_ASSETS ? [...slots, symbol] : slots;
}
