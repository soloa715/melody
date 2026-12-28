// The order in which songs are downloaded, and what happens when one doesn't work. No
// song is dropped without saying so: trouble with YouTube or the connection makes the
// whole queue wait and go on by itself, trouble with one song gets it a second try.

import type { Track } from './api';

export interface Trouble {
  why: string;
  /** Other songs wouldn't work either right now. */
  everything: boolean;
  /** It is certainly about this song: YouTube answered, but doesn't have it. */
  sure?: boolean;
}

export interface Failed {
  track: Track;
  why: string;
}

const SECOND = 1000;
/** How long the queue waits, longer each time it still doesn't work. */
export const WAITS = [15, 60, 180, 300, 600].map((s) => s * SECOND);
/** This many different songs failing in a row isn't about the songs. */
const IN_A_ROW = 4;
/** How often the queue waits for that before it is about the songs after all. */
const DOUBTS = 3;

interface Entry {
  track: Track;
  /** How often it failed by itself. */
  tries: number;
}

export class DownloadQueue {
  waiting: Entry[] = [];
  /** Songs that didn't work twice. */
  failed: Failed[] = [];
  /** Until when nothing is started, and why. */
  pausedUntil = 0;
  pausedWhy = '';
  /** Pauses since the last song that worked. */
  pauses = 0;
  private doubts = 0;
  private row: Entry[] = [];

  add(track: Track) {
    this.failed = this.failed.filter((f) => f.track.uri !== track.uri);
    // Songs that failed in an earlier round say nothing about this one.
    if (!this.waiting.length) this.row = [];
    this.waiting.push({ track, tries: 0 });
  }

  /** The next song to download, or null while there is none or it has to wait. */
  take(now: number): Entry | null {
    if (now < this.pausedUntil) return null;
    return this.waiting.shift() ?? null;
  }

  worked() {
    this.pauses = 0;
    this.doubts = 0;
    this.row = [];
    this.pausedUntil = 0;
    this.pausedWhy = '';
  }

  didnt(entry: Entry, trouble: Trouble, now: number) {
    if (trouble.everything) {
      this.waiting.unshift(entry);
      return this.pause(trouble.why, now);
    }
    entry.tries++;
    if (!trouble.sure && !this.row.includes(entry)) this.row.push(entry);
    if (!trouble.sure && this.row.length >= IN_A_ROW && this.doubts < DOUBTS) {
      this.doubts++;
      // They get their try back.
      for (const e of this.row) {
        e.tries--;
        this.failed = this.failed.filter((f) => f.track.uri !== e.track.uri);
        if (!this.waiting.includes(e)) this.waiting.push(e);
      }
      this.row = [];
      return this.pause(trouble.why, now);
    }
    // At the end of the queue, so that it doesn't hold up the others.
    if (entry.tries < 2) this.waiting.push(entry);
    else this.failed = [...this.failed, { track: entry.track, why: trouble.why }];
  }

  private pause(why: string, now: number) {
    // Two songs at once can report the same trouble.
    if (now < this.pausedUntil) return;
    this.pausedUntil = now + WAITS[Math.min(this.pauses, WAITS.length - 1)];
    this.pausedWhy = why;
    this.pauses++;
  }

  /** Goes on right away. */
  wake() {
    this.pausedUntil = 0;
  }

  drop(uris: Set<string>) {
    this.waiting = this.waiting.filter((e) => !uris.has(e.track.uri));
  }
}
