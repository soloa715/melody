// Layout, motion and touch helpers shared by the phone and desktop screens.

import { isPhone } from './api';
import { settings } from './state.svelte';

const COMPACT = '(max-width: 700px), (max-height: 500px) and (pointer: coarse)';

class Ui {
  /** Phone layout: tabs at the bottom, full-screen player, bottom sheets. */
  compact = $state(false);
  reduced = $state(false);

  constructor() {
    if (typeof matchMedia === 'undefined') return;
    const small = matchMedia(COMPACT);
    this.compact = small.matches;
    small.addEventListener('change', () => (this.compact = small.matches));
    const reduce = matchMedia('(prefers-reduced-motion: reduce)');
    this.reduced = reduce.matches;
    reduce.addEventListener('change', () => (this.reduced = reduce.matches));
  }

  get motion() {
    return settings.motion && !this.reduced;
  }
}

export const ui = new Ui();

/** Length of a transition: none when animations are off here or in the system settings. */
export const ms = (n: number) => (ui.motion ? n : 0);

/** A light tap of the phone's vibration motor. */
export function haptic(length = 8) {
  if (isPhone && settings.haptics) navigator.vibrate?.(length);
}

export interface DragInfo {
  dx: number;
  dy: number;
  /** Speed at release, in pixels per millisecond. */
  vx: number;
  vy: number;
  axis: 'x' | 'y';
}

export interface DragOptions {
  /** Directions this element handles; the browser keeps scrolling in the other one. */
  axis: 'x' | 'y' | 'both';
  move: (d: DragInfo) => void;
  /** `done` is false when the browser took the gesture over (a scroll). */
  end: (d: DragInfo, done: boolean) => void;
  disabled?: boolean;
}

/** Finger drags with axis locking. A drag never counts as a tap on what's underneath. */
export function drag(node: HTMLElement, options: DragOptions) {
  let o = options;
  let id: number | null = null;
  let x0 = 0;
  let y0 = 0;
  let axis: 'x' | 'y' | null = null;
  let last = { x: 0, y: 0, t: 0 };
  let v = { x: 0, y: 0 };
  const touch = () =>
    (node.style.touchAction = o.disabled ? '' : { x: 'pan-y', y: 'pan-x', both: 'none' }[o.axis]);
  touch();

  const info = (e: PointerEvent): DragInfo => ({
    dx: e.clientX - x0,
    dy: e.clientY - y0,
    vx: v.x,
    vy: v.y,
    axis: axis!,
  });

  function down(e: PointerEvent) {
    if (o.disabled || id !== null || (e.pointerType === 'mouse' && e.button !== 0)) return;
    // Sliders and text boxes keep their own dragging.
    if ((e.target as HTMLElement).closest('input, textarea, select')) return;
    id = e.pointerId;
    axis = null;
    x0 = e.clientX;
    y0 = e.clientY;
    v = { x: 0, y: 0 };
    last = { x: x0, y: y0, t: e.timeStamp };
  }
  function move(e: PointerEvent) {
    if (e.pointerId !== id) return;
    if (!axis) {
      const ax = Math.abs(e.clientX - x0);
      const ay = Math.abs(e.clientY - y0);
      if (Math.max(ax, ay) < 9) return;
      const found = ax > ay ? 'x' : 'y';
      if (o.axis !== 'both' && o.axis !== found) {
        id = null;
        return;
      }
      axis = found;
      node.setPointerCapture(id);
    }
    const dt = Math.max(1, e.timeStamp - last.t);
    v = { x: (e.clientX - last.x) / dt, y: (e.clientY - last.y) / dt };
    last = { x: e.clientX, y: e.clientY, t: e.timeStamp };
    o.move(info(e));
  }
  function finish(e: PointerEvent, done: boolean) {
    if (e.pointerId !== id) return;
    if (axis) {
      if (done) {
        const stop = (c: Event) => (c.stopPropagation(), c.preventDefault());
        addEventListener('click', stop, { capture: true, once: true });
        setTimeout(() => removeEventListener('click', stop, true), 50);
      }
      o.end(info(e), done);
    }
    id = null;
    axis = null;
  }
  const up = (e: PointerEvent) => finish(e, true);
  const cancel = (e: PointerEvent) => finish(e, false);
  node.addEventListener('pointerdown', down);
  node.addEventListener('pointermove', move);
  node.addEventListener('pointerup', up);
  node.addEventListener('pointercancel', cancel);
  return {
    update(next: DragOptions) {
      o = next;
      touch();
    },
    destroy() {
      node.removeEventListener('pointerdown', down);
      node.removeEventListener('pointermove', move);
      node.removeEventListener('pointerup', up);
      node.removeEventListener('pointercancel', cancel);
    },
  };
}
