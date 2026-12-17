// The input rules of the canvases (the 2D pattern and the 3D view): which pointer draws or
// edits, which only moves the view, which is a palm, and when a press is a long press. No DOM: a
// pane gives it pointer samples and a sink that does the work (canvas-input.ts has the DOM part).
// All canvases of the window share one InputSession, so pen mode and palm rejection are the same
// everywhere.
//
// - Mouse (and any pointer type that is not pen or touch): goes to the sink at once. It does not
//   change pen mode or the palm rule, and has no long press (it has a right button).
// - Pen mode: the first pen contact turns it on (InputSession.penMode). Then a finger only pans and
//   zooms (route 'navigate'); the pen draws and edits. Without a pen, a finger draws and edits
//   (route 'tools': a tap is a click). The user can turn pen mode off; the next pen contact turns it on.
// - Finger edit drag (without pen mode): when one finger starts to drag, the sink says once, from
//   the down position, if the drag edits there (dragEdits: e.g. a point under the finger). Then it
//   is route 'edit' (the tools get it as a pen drag), else route 'tools' (it pans). Another pointer
//   that goes down stops the edit (sink.cancel: the project goes back); a second finger then pans
//   and pinches with the first finger, the pen makes it a palm.
// - Palm rejection: while a pen touches a canvas, and for PALM_MS after the last pen event (contact
//   or hover), a new finger is ignored until it lifts. A finger that already pans continues. When
//   the pen touches down, a finger that has not moved yet is ignored from then on (likely the palm).
// - Held press: a single finger, or the pen with its tip (button 0), goes to the sink only when it
//   is a tap (it lifts), a drag (it moves more than pressSlop), or a gesture (a second pointer goes
//   down). If it stays for LONG_PRESS_MS, it is a long press: the sink opens the context menu and
//   never gets the pointer, so a long press does not also draw, drag or pan. In pen mode a finger
//   has no tap and no long press: it pans when it moves, and does nothing when it lifts. A sink
//   without longPress (the 3D view has no context menu) has no long press: a still press stays
//   held until it is a tap, a drag or a gesture.
// - Hover (a mouse or a pen that moves without a press, e.g. Apple Pencil hover): goes to the sink
//   as a move, for the same highlight as the mouse. Nothing may depend on hover.

/** A press that stays this long (ms) without moving is a long press: it opens the context menu. */
export const LONG_PRESS_MS = 500;
/** For this long (ms) after the last pen event, a new finger is a palm. */
export const PALM_MS = 500;
/** After a long press of the pen, the browser's own context menu event in this time (ms) is the same press. */
const NATIVE_MENU_MS = 1000;

/** A held press that moves more than this (CSS px) is a drag. A finger is less steady than a pen. */
export function pressSlop(pointerType: string): number {
  return pointerType === 'touch' ? 10 : 6;
}

/** Apple Pencil data, for the tools. Not used yet: pressure and tilt do not change geometry. */
export interface PenData {
  /** 0 to 1 (PointerEvent.pressure): 0.5 for a pressed mouse button. */
  pressure?: number;
  /** Degrees, -90 to 90 (PointerEvent.tiltX and tiltY). */
  tiltX?: number;
  tiltY?: number;
}

/** A pointer event. x and y are CSS px from the top-left corner of the canvas. */
export interface PointerSample extends PenData {
  pointerId: number;
  /** 'mouse', 'pen' or 'touch'. Another value is a mouse. */
  pointerType: string;
  /** PointerEvent.button: 0 primary (pen tip, finger), 1 middle, 2 secondary. */
  button: number;
  x: number;
  y: number;
  /** PointerEvent.timeStamp, ms. Optional (tests): then the policy's clock. */
  time?: number;
}

/**
 * Where a pointer goes. 'tools': the pane routes it as before (its navigation for Space, the
 * middle button and fingers, else the tools; a finger tap is a click). 'navigate': only pan and zoom.
 * 'edit': a drag of one finger that edits (PointerSink.dragEdits): the tools get it as a pen drag,
 * navigation does not.
 */
export type PointerRoute = 'tools' | 'navigate' | 'edit';

/** What the pane does. The sink gets move, up and cancel only for a pointer that it got down for, and hover moves. */
export interface PointerSink<P extends PointerSample> {
  /** A pointer goes down (maybe later than the DOM event, at its first position). Returns true if the pane uses it. */
  down(p: P, route: PointerRoute): boolean;
  /** A pointer of the sink moves, or a mouse or pen hovers (route 'tools', no down before). */
  move(p: P, route: PointerRoute): void;
  up(p: P, route: PointerRoute): void;
  /** The browser stopped the pointer (pointercancel, lost capture), or the policy reset. */
  cancel(p: P, route: PointerRoute): void;
  /**
   * Optional. A finger or the pen stayed still for LONG_PRESS_MS at `p` (its down position): open
   * the context menu there. Without it, a still press waits for a tap, a drag or a gesture.
   */
  longPress?(p: P): void;
  /**
   * Optional. One finger without pen mode starts to drag: true if a drag from `p` (its down
   * position) edits there (route 'edit'), false if it pans (route 'tools'). Asked once per press.
   */
  dragEdits?(p: P): boolean;
}

/**
 * What the pane does with the DOM event of a pointerdown.
 * - 'ignored': a palm. Prevent the default; do not capture or focus.
 * - 'held': the policy keeps it for now. Prevent the default, capture it, focus the canvas.
 * - 'taken': the sink uses it. As for 'held'.
 * - 'free': nothing uses it (e.g. a right click): leave it to the browser.
 */
export type DownResult = 'ignored' | 'held' | 'taken' | 'free';

/** Time and timers; tests give a fake one. */
export interface PolicyClock {
  now(): number;
  setTimeout(run: () => void, ms: number): unknown;
  clearTimeout(handle: unknown): void;
}

const systemClock: PolicyClock = {
  now: () => performance.now(),
  setTimeout: (run, ms) => setTimeout(run, ms),
  clearTimeout: (handle) => clearTimeout(handle as ReturnType<typeof setTimeout>),
};

type Kind = 'mouse' | 'pen' | 'touch';

function kindOf(pointerType: string): Kind {
  return pointerType === 'pen' || pointerType === 'touch' ? pointerType : 'mouse';
}

/** The pen state of the window, shared by all canvases. UI state, not a command. */
export class InputSession {
  /** On after the first pen contact in this session: fingers only pan and zoom. */
  penMode = $state(false);
  #pensDown = new Set<number>();
  #lastPen = -Infinity;
  #lastPenDown = -Infinity;

  /** Fingers draw and edit again, until the pen touches a canvas again. */
  turnOffPenMode(): void {
    this.penMode = false;
  }

  /** For PointerPolicy: a pen touches a canvas. */
  penDown(pointerId: number, now: number): void {
    this.#pensDown.add(pointerId);
    this.#lastPen = now;
    this.#lastPenDown = now;
    this.penMode = true;
  }

  /** For PointerPolicy: a pen moves, with or without contact (hover). */
  penMove(now: number): void {
    this.#lastPen = now;
  }

  /** For PointerPolicy: a pen lifts, or the browser stopped it. */
  penUp(pointerId: number, now: number): void {
    this.#pensDown.delete(pointerId);
    this.#lastPen = now;
  }

  /** True while a pen touches a canvas or was used in the last PALM_MS: a new finger is a palm. */
  palmTime(now: number): boolean {
    return this.#pensDown.size > 0 || now - this.#lastPen < PALM_MS;
  }

  /** True if a pen touched a canvas at or after `time`. */
  penDownSince(time: number): boolean {
    return this.#lastPenDown >= time;
  }
}

interface Press<P> {
  down: P;
  /** The last position (down or move). */
  last: P;
  kind: Kind;
  route: PointerRoute;
  /** held: not given to the sink yet. passed: the sink has it. ignored: a palm, or a long press that opened the menu. */
  state: 'held' | 'passed' | 'ignored';
  at: number;
  timer: unknown;
}

/** The input rules of one canvas. See the top of this file. */
export class PointerPolicy<P extends PointerSample = PointerSample> {
  readonly session: InputSession;
  #sink: PointerSink<P>;
  #clock: PolicyClock;
  #presses = new Map<number, Press<P>>();
  #lastPenLongPress = -Infinity;

  constructor(session: InputSession, sink: PointerSink<P>, clock: PolicyClock = systemClock) {
    this.session = session;
    this.#sink = sink;
    this.#clock = clock;
  }

  /** pointerdown. */
  down(p: P): DownResult {
    const now = this.#clock.now();
    const kind = kindOf(p.pointerType);
    this.#drop(p.pointerId); // it went down again without an up
    if (kind === 'pen') {
      this.session.penDown(p.pointerId, now);
      for (const press of this.#presses.values()) if (press.kind === 'touch' && press.state === 'held') this.#ignore(press);
    } else if (kind === 'touch' && this.session.palmTime(now)) {
      this.#track(p, kind, 'tools', 'ignored', now);
      return 'ignored';
    }
    // Another pointer during a finger edit drag: a pinch, or the pen. The edit stops.
    for (const press of this.#presses.values()) {
      if (press.route === 'edit' && press.state === 'passed') this.#stopEdit(press, kind === 'pen');
    }
    const others = [...this.#presses.values()].filter((press) => press.state !== 'ignored');
    // A second pointer: a pinch, or two pointers at once. A held press is not a tap or a long press now.
    for (const press of others) if (press.state === 'held') this.#release(press);
    const route: PointerRoute = kind === 'touch' && this.session.penMode ? 'navigate' : 'tools';
    if (others.length === 0 && (kind === 'touch' || (kind === 'pen' && p.button === 0))) {
      const press = this.#track(p, kind, route, 'held', now);
      if (route === 'tools' && this.#sink.longPress) {
        press.timer = this.#clock.setTimeout(() => this.#longPress(press), LONG_PRESS_MS);
      }
      return 'held';
    }
    if (!this.#sink.down(p, route)) return 'free';
    this.#track(p, kind, route, 'passed', now);
    return 'taken';
  }

  /** pointermove, also without a press (hover). */
  move(p: P): void {
    const kind = kindOf(p.pointerType);
    if (kind === 'pen') this.session.penMove(this.#clock.now());
    const press = this.#presses.get(p.pointerId);
    if (!press) {
      if (kind !== 'touch') this.#sink.move(p, 'tools');
      return;
    }
    press.last = p;
    if (press.state === 'held') {
      if (this.#stale(press)) return this.#ignore(press);
      if (Math.hypot(p.x - press.down.x, p.y - press.down.y) <= pressSlop(press.kind)) return;
      this.#release(press, true);
    }
    if (press.state === 'passed') this.#sink.move(p, press.route);
  }

  /** pointerup. */
  up(p: P): void {
    if (kindOf(p.pointerType) === 'pen') this.session.penUp(p.pointerId, this.#clock.now());
    const press = this.#presses.get(p.pointerId);
    if (!press) return;
    // Held for LONG_PRESS_MS, but the timer has not run: on a busy main thread the browser can give
    // the up before a late timer. It is a long press all the same (by the events' own times).
    const late = press.state === 'held' && press.timer !== null && this.#heldFor(press, p) >= LONG_PRESS_MS;
    this.#forget(press);
    if (late) return this.#longPress(press);
    if (press.state === 'held') {
      // A tap. In pen mode a finger does not tap, and a finger from before the pen touched down is a palm.
      if (press.route === 'navigate' || this.#stale(press)) return;
      this.#release(press);
    }
    if (press.state === 'passed') this.#sink.up(p, press.route);
  }

  /** pointercancel and lost pointer capture. */
  cancel(p: P): void {
    if (kindOf(p.pointerType) === 'pen') this.session.penUp(p.pointerId, this.#clock.now());
    const press = this.#presses.get(p.pointerId);
    if (!press) return;
    this.#forget(press);
    if (press.state === 'passed') this.#sink.cancel(p, press.route);
  }

  /**
   * False for a browser context menu event (a PointerEvent's pointerType) that a finger or pen long
   * press makes (Android, Windows): the policy opens the menu itself, so there is one path. True
   * for the mouse, the keyboard and the pen's side button.
   */
  allowsNativeContextMenu(pointerType: string): boolean {
    const kind = kindOf(pointerType);
    if (kind === 'touch') return false;
    if (kind === 'mouse') return true;
    const pressed = [...this.#presses.values()].some((press) => press.kind === 'pen' && press.state !== 'passed');
    return !pressed && this.#clock.now() - this.#lastPenLongPress >= NATIVE_MENU_MS;
  }

  /** Forgets all pointers (window blur, canvas removed). The sink resets its own state. */
  reset(): void {
    const now = this.#clock.now();
    for (const press of [...this.#presses.values()]) {
      this.#forget(press);
      if (press.kind === 'pen') this.session.penUp(press.down.pointerId, now);
    }
  }

  #track(p: P, kind: Kind, route: PointerRoute, state: Press<P>['state'], at: number): Press<P> {
    const press: Press<P> = { down: p, last: p, kind, route, state, at, timer: null };
    this.#presses.set(p.pointerId, press);
    return press;
  }

  #forget(press: Press<P>) {
    if (press.timer !== null) this.#clock.clearTimeout(press.timer);
    press.timer = null;
    if (this.#presses.get(press.down.pointerId) === press) this.#presses.delete(press.down.pointerId);
  }

  /** A pointer with a press already: the browser lost its up. */
  #drop(pointerId: number) {
    const press = this.#presses.get(pointerId);
    if (!press) return;
    this.#forget(press);
    if (press.state === 'passed') this.#sink.cancel(press.down, press.route);
  }

  /** Gives a held press to the sink, at its down position. `drag`: it moved more than pressSlop. */
  #release(press: Press<P>, drag = false) {
    if (press.timer !== null) this.#clock.clearTimeout(press.timer);
    press.timer = null;
    if (this.#stale(press)) return this.#ignore(press);
    press.state = 'passed';
    // A held press is the only pointer: one finger that starts to drag. Decided once, from where it went down.
    if (drag && press.kind === 'touch' && press.route === 'tools' && this.#sink.dragEdits?.(press.down)) press.route = 'edit';
    if (this.#sink.down(press.down, press.route)) return;
    press.state = 'ignored'; // nothing uses it: its moves are hover moves
    this.#forget(press);
  }

  /** Another pointer went down during a finger edit drag: the edit stops. The finger pans now, or with the pen it is a palm. */
  #stopEdit(press: Press<P>, palm: boolean) {
    this.#sink.cancel(press.last, 'edit');
    press.route = 'tools';
    if (palm || !this.#sink.down(press.last, 'tools')) this.#ignore(press);
  }

  #ignore(press: Press<P>) {
    if (press.timer !== null) this.#clock.clearTimeout(press.timer);
    press.timer = null;
    press.state = 'ignored';
  }

  /** A held finger from before a pen touched down (on any canvas): likely the palm. */
  #stale(press: Press<P>): boolean {
    return press.kind === 'touch' && this.session.penDownSince(press.at);
  }

  /** How long `press` was down when `up` came, ms: from the events' times if both have one. */
  #heldFor(press: Press<P>, up: P): number {
    const [from, to] = [press.down.time, up.time];
    return from !== undefined && to !== undefined ? to - from : this.#clock.now() - press.at;
  }

  #longPress(press: Press<P>) {
    press.timer = null;
    if (press.state !== 'held') return;
    if (this.#stale(press)) return this.#ignore(press);
    press.state = 'ignored'; // the rest of this press goes nowhere
    if (press.kind === 'pen') this.#lastPenLongPress = this.#clock.now();
    this.#sink.longPress?.(press.down);
  }
}
