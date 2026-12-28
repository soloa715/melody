// Long lists only draw the rows on screen (and some around them). With thousands of
// songs, making every row took seconds.

import { untrack } from 'svelte';

/** Lists up to this long are drawn whole: they're quick, and Ctrl+F style tricks work. */
const SMALL = 120;
/** Rows drawn above and below the visible ones. */
const EXTRA = 12;

export class RowWindow {
  private top = $state(0);
  private view = $state(typeof innerHeight === 'number' ? innerHeight : 900);

  /** `count` and `height` (of one row, in pixels) are asked again when they change.
   *  `first`: a row that should be there from the start, such as the playing song. */
  constructor(
    private count: () => number,
    private height: () => number,
    first = 0,
  ) {
    this.top = untrack(() => Math.max(0, first * height()));
  }

  private get whole() {
    return this.count() <= SMALL;
  }
  // In steps, so scrolling by a few pixels changes nothing.
  start = $derived.by(() => {
    if (this.whole) return 0;
    const i = Math.floor(this.top / this.height()) - EXTRA;
    return Math.max(0, Math.min(this.count() - 1, Math.floor(i / 6) * 6));
  });
  end = $derived.by(() => {
    if (this.whole) return this.count();
    const n = Math.ceil(this.view / this.height()) + 2 * EXTRA + 6;
    return Math.min(this.count(), this.start + n);
  });
  /** Empty space standing in for the rows that aren't drawn. */
  before = $derived(this.start * this.height());
  after = $derived((this.count() - this.end) * this.height());

  /** For the element that holds the rows: follows whatever box scrolls it. */
  attach = (node: HTMLElement) => {
    const look = () => {
      // Where the list begins, relative to the top of the window.
      const box = node.scrollHeight > node.clientHeight + 1 ? node.scrollTop : 0;
      this.top = Math.max(0, box - Math.min(0, node.getBoundingClientRect().top));
      this.view = innerHeight;
    };
    // Scroll events don't bubble, but they can be caught on the way down.
    addEventListener('scroll', look, { capture: true, passive: true });
    addEventListener('resize', look);
    return {
      destroy() {
        removeEventListener('scroll', look, true);
        removeEventListener('resize', look);
      },
    };
  };
}
