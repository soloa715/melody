// The last things searched for, newest first. Kept on this device only.

const KEY = 'melody.searches';
const MAX = 8;

function load(): string[] {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? '[]');
    return Array.isArray(v) ? v.filter((s) => typeof s === 'string').slice(0, MAX) : [];
  } catch {
    return [];
  }
}

class Searches {
  recent = $state<string[]>(load());

  private set(list: string[]) {
    this.recent = list.slice(0, MAX);
    localStorage.setItem(KEY, JSON.stringify(this.recent));
  }

  add(query: string) {
    const q = query.trim();
    if (q.length < 2) return;
    const same = (s: string) => s.toLowerCase() === q.toLowerCase();
    this.set([q, ...this.recent.filter((s) => !same(s))]);
  }

  remove(query: string) {
    this.set(this.recent.filter((s) => s !== query));
  }

  clear() {
    this.set([]);
  }
}

export const searches = new Searches();
