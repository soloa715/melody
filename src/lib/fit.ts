const SMALLEST = 168;
const LARGEST = 260;

/** How wide cards are so that whole ones fill a row, without getting huge when there are few. */
export function fitCards(width: number, count: number, gap: number): number {
  const fit = Math.floor((width + gap) / (SMALLEST + gap));
  const shown = Math.max(1, Math.min(count, fit));
  return Math.min(LARGEST, Math.floor((width - gap * (shown - 1)) / shown));
}
