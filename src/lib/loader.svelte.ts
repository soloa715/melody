// Small helper for pages that load online data: tracks loading/error state and
// ignores responses that arrive after a newer request.

export class Loader<T> {
  data = $state<T | null>(null);
  loading = $state(false);
  error = $state<string | null>(null);
  private seq = 0;

  async run(fn: () => Promise<T>) {
    const n = ++this.seq;
    this.loading = true;
    this.error = null;
    try {
      const d = await fn();
      if (n === this.seq) this.data = d;
    } catch (e) {
      if (n === this.seq) this.error = String(e);
    } finally {
      if (n === this.seq) this.loading = false;
    }
  }
}
