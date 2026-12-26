import { describe, expect, it, vi } from 'vitest';

vi.stubGlobal('localStorage', { getItem: () => null, setItem: () => {} });
const { arrange } = await import('./looks.svelte');

describe('arrange', () => {
  it('puts pinned ones first and the others in their folders', () => {
    const looks: Record<string, { pinned?: boolean; folder?: string }> = {
      b: { pinned: true, folder: 'Gym' },
      c: { folder: 'Work' },
      d: { folder: 'Gym' },
      e: { folder: 'Work' },
    };
    const list = ['a', 'b', 'c', 'd', 'e'].map((id) => ({ id }));
    const got = arrange(list, (id) => looks[id] ?? {});
    expect(got.pinned.map((p) => p.id)).toEqual(['b']);
    expect(got.folders.map((f) => [f.name, f.items.map((p) => p.id)])).toEqual([
      ['Gym', ['d']],
      ['Work', ['c', 'e']],
    ]);
    expect(got.rest.map((p) => p.id)).toEqual(['a']);
  });
});
