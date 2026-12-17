import { describe, expect, it } from 'vitest';
import {
  InputSession,
  LONG_PRESS_MS,
  PALM_MS,
  PointerPolicy,
  pressSlop,
  type PointerRoute,
  type PointerSample,
  type PolicyClock,
} from '../input/pointer-policy.svelte.js';
import { TAP_SLOP, TAP_TIME } from '../pattern/tools.svelte.js';

/** A clock whose time moves only with wait(); due timers run in order. */
function fakeClock() {
  let time = 0;
  let next = 1;
  let timers: { id: number; at: number; run: () => void }[] = [];
  const clock: PolicyClock = {
    now: () => time,
    setTimeout: (run, ms) => {
      const id = next++;
      timers.push({ id, at: time + ms, run });
      return id;
    },
    clearTimeout: (id) => {
      timers = timers.filter((t) => t.id !== id);
    },
  };
  const wait = (ms: number) => {
    const end = time + ms;
    for (;;) {
      const due = timers.filter((t) => t.at <= end).sort((a, b) => a.at - b.at)[0];
      if (!due) break;
      timers = timers.filter((t) => t !== due);
      time = due.at;
      due.run();
    }
    time = end;
  };
  return { clock, wait };
}

/** A pane that records what the policy gives it: "down touch#1 10,20 tools". */
function setup(session = new InputSession(), clock = fakeClock()) {
  const calls: string[] = [];
  const samples: PointerSample[] = [];
  /** The down positions that dragEdits was asked about. */
  const asked: string[] = [];
  let takes = true;
  let edits = (_p: PointerSample) => false;
  const name = (p: PointerSample) => `${p.pointerType}#${p.pointerId} ${p.x},${p.y}`;
  const policy = new PointerPolicy(
    session,
    {
      down: (p, route: PointerRoute) => {
        calls.push(`down ${name(p)} ${route}`);
        samples.push(p);
        return takes;
      },
      move: (p, route) => void calls.push(`move ${name(p)} ${route}`),
      up: (p, route) => void calls.push(`up ${name(p)} ${route}`),
      cancel: (p, route) => void calls.push(`cancel ${name(p)} ${route}`),
      longPress: (p) => void calls.push(`longPress ${name(p)}`),
      dragEdits: (p) => {
        asked.push(name(p));
        return edits(p);
      },
    },
    clock.clock,
  );
  return {
    session,
    policy,
    wait: clock.wait,
    samples,
    /** The calls since the last take(). */
    take: () => calls.splice(0),
    refuse: () => (takes = false),
    asked,
    /** The pane edits a drag that starts where `where` is true (e.g. a point there). */
    editWhere: (where: (p: PointerSample) => boolean) => (edits = where),
  };
}

const sample = (pointerType: string, pointerId: number, x: number, y: number, extra: Partial<PointerSample> = {}): PointerSample => ({
  pointerId,
  pointerType,
  button: 0,
  x,
  y,
  ...extra,
});
const mouse = (x: number, y: number, extra: Partial<PointerSample> = {}) => sample('mouse', 1, x, y, extra);
const pen = (x: number, y: number, extra: Partial<PointerSample> = {}) => sample('pen', 2, x, y, extra);
const finger = (id: number, x: number, y: number) => sample('touch', id, x, y);

describe('mouse', () => {
  it('goes to the pane at once, with no long press, pen mode or palm rule', () => {
    const { policy, session, take, wait } = setup();
    expect(policy.down(mouse(10, 10))).toBe('taken');
    expect(take()).toEqual(['down mouse#1 10,10 tools']);
    wait(LONG_PRESS_MS * 2);
    policy.move(mouse(12, 10));
    policy.up(mouse(12, 10));
    expect(take()).toEqual(['move mouse#1 12,10 tools', 'up mouse#1 12,10 tools']);
    expect(session.penMode).toBe(false);
    expect(policy.down(finger(5, 0, 0)), 'a finger after the mouse is no palm').toBe('held');
  });

  it('hover moves go to the pane; a button that nothing takes is free and its up goes nowhere', () => {
    const { policy, take, refuse } = setup();
    policy.move(mouse(3, 4));
    expect(take()).toEqual(['move mouse#1 3,4 tools']);
    refuse();
    expect(policy.down(mouse(3, 4, { button: 2 }))).toBe('free');
    policy.up(mouse(3, 4, { button: 2 }));
    expect(take()).toEqual(['down mouse#1 3,4 tools']);
    expect(policy.allowsNativeContextMenu('mouse')).toBe(true);
  });
});

describe('touch-only session', () => {
  it('a tap goes to the pane at its up, route tools (a finger draws)', () => {
    const { policy, take, wait } = setup();
    expect(policy.down(finger(1, 100, 100))).toBe('held');
    policy.move(finger(1, 103, 102));
    wait(100);
    expect(take(), 'nothing before it is a tap').toEqual([]);
    policy.up(finger(1, 103, 102));
    expect(take()).toEqual(['down touch#1 100,100 tools', 'up touch#1 103,102 tools']);
  });

  it('a drag goes to the pane when it moves more than the slop, from its first position', () => {
    const { policy, take } = setup();
    policy.down(finger(1, 100, 100));
    policy.move(finger(1, 100 + pressSlop('touch'), 100));
    expect(take()).toEqual([]);
    policy.move(finger(1, 115, 100));
    policy.move(finger(1, 130, 100));
    policy.up(finger(1, 130, 100));
    expect(take()).toEqual([
      'down touch#1 100,100 tools',
      'move touch#1 115,100 tools',
      'move touch#1 130,100 tools',
      'up touch#1 130,100 tools',
    ]);
  });

  it('two fingers go to the pane at once (pinch), with no long press', () => {
    const { policy, take, wait } = setup();
    policy.down(finger(1, 100, 100));
    expect(policy.down(finger(2, 200, 100))).toBe('taken');
    wait(LONG_PRESS_MS * 2);
    policy.move(finger(2, 210, 100));
    expect(take()).toEqual(['down touch#1 100,100 tools', 'down touch#2 200,100 tools', 'move touch#2 210,100 tools']);
  });
});

describe('long press', () => {
  it('after LONG_PRESS_MS without moving: the context menu at the down position, and the pointer goes nowhere', () => {
    const { policy, take, wait } = setup();
    policy.down(finger(1, 50, 60));
    policy.move(finger(1, 50 + pressSlop('touch') - 1, 60));
    wait(LONG_PRESS_MS - 1);
    expect(take()).toEqual([]);
    wait(1);
    expect(take()).toEqual(['longPress touch#1 50,60']);
    policy.move(finger(1, 150, 60));
    policy.up(finger(1, 150, 60));
    expect(take(), 'no draw, no pan, no tap').toEqual([]);
  });

  it('a late timer (busy main thread): an up after LONG_PRESS_MS is a long press, by the events\' times', () => {
    const { policy, take } = setup();
    // The clock does not move: the timer has not run when the up comes.
    policy.down(sample('touch', 1, 50, 60, { time: 1000 }));
    policy.up(sample('touch', 1, 50, 60, { time: 1000 + LONG_PRESS_MS }));
    expect(take(), 'the menu, no tap').toEqual(['longPress touch#1 50,60']);
    // A short press whose up comes late is still a tap.
    policy.down(sample('touch', 2, 50, 60, { time: 2000 }));
    policy.up(sample('touch', 2, 50, 60, { time: 2000 + LONG_PRESS_MS - 1 }));
    expect(take()).toEqual(['down touch#2 50,60 tools', 'up touch#2 50,60 tools']);
    // The pen too.
    policy.down(sample('pen', 3, 5, 6, { time: 3000 }));
    policy.up(sample('pen', 3, 5, 6, { time: 3000 + LONG_PRESS_MS + 200 }));
    expect(take()).toEqual(['longPress pen#3 5,6']);
  });

  it('a move beyond the slop cancels it', () => {
    const { policy, take, wait } = setup();
    policy.down(finger(1, 50, 60));
    wait(LONG_PRESS_MS - 100);
    policy.move(finger(1, 50, 60 + pressSlop('touch') + 1));
    wait(LONG_PRESS_MS);
    expect(take()).toEqual(['down touch#1 50,60 tools', 'move touch#1 50,71 tools']);
  });

  it('an up or a second finger before it cancels it', () => {
    const { policy, take, wait } = setup();
    policy.down(finger(1, 0, 0));
    policy.up(finger(1, 0, 0));
    policy.down(finger(2, 0, 0));
    policy.down(finger(3, 50, 0));
    wait(LONG_PRESS_MS * 2);
    expect(take().filter((c) => c.startsWith('longPress'))).toEqual([]);
  });

  it('a sink without longPress (the 3D view) has none: a still press waits, then drags or taps', () => {
    const calls: string[] = [];
    const name = (p: PointerSample) => `${p.pointerType}#${p.pointerId} ${p.x},${p.y}`;
    const { clock, wait } = fakeClock();
    const policy = new PointerPolicy(
      new InputSession(),
      {
        down: (p, route) => (calls.push(`down ${name(p)} ${route}`), true),
        move: (p, route) => void calls.push(`move ${name(p)} ${route}`),
        up: (p, route) => void calls.push(`up ${name(p)} ${route}`),
        cancel: (p, route) => void calls.push(`cancel ${name(p)} ${route}`),
      },
      clock,
    );
    policy.down(finger(1, 50, 60));
    wait(LONG_PRESS_MS * 3);
    expect(calls).toEqual([]);
    policy.move(finger(1, 80, 60));
    policy.up(finger(1, 80, 60));
    policy.down(pen(10, 10));
    wait(LONG_PRESS_MS * 3);
    policy.up(pen(10, 10));
    expect(calls).toEqual([
      'down touch#1 50,60 tools',
      'move touch#1 80,60 tools',
      'up touch#1 80,60 tools',
      'down pen#2 10,10 tools',
      'up pen#2 10,10 tools',
    ]);
  });

  it('works with the pen (a smaller slop), and the browser menu of the same press is dropped', () => {
    const { policy, take, wait } = setup();
    policy.down(pen(20, 20));
    policy.move(pen(20 + pressSlop('pen'), 20));
    expect(policy.allowsNativeContextMenu('pen'), 'while the pen is held').toBe(false);
    wait(LONG_PRESS_MS);
    expect(take()).toEqual(['longPress pen#2 20,20']);
    policy.up(pen(26, 20));
    expect(take(), 'no point drawn').toEqual([]);
    expect(policy.allowsNativeContextMenu('pen'), 'just after the long press').toBe(false);
    expect(policy.allowsNativeContextMenu('touch'), 'a finger: always the policy').toBe(false);
    wait(1000);
    expect(policy.allowsNativeContextMenu('pen'), 'the pen side button').toBe(true);
    expect(policy.allowsNativeContextMenu('mouse')).toBe(true);
    expect(policy.allowsNativeContextMenu(''), 'keyboard').toBe(true);
  });

  it('a pen tap and a pen drag go to the pane (the drag from its first position)', () => {
    const { policy, take } = setup();
    policy.down(pen(20, 20));
    policy.up(pen(21, 20));
    expect(take()).toEqual(['down pen#2 20,20 tools', 'up pen#2 21,20 tools']);
    policy.down(pen(20, 20));
    policy.move(pen(20 + pressSlop('pen') + 1, 20));
    expect(take()).toEqual(['down pen#2 20,20 tools', 'move pen#2 27,20 tools']);
  });

  it('agrees with the tools: a tap moves at most TAP_SLOP and is shorter than TAP_TIME', () => {
    expect(pressSlop('touch')).toBe(TAP_SLOP);
    expect(LONG_PRESS_MS).toBe(TAP_TIME);
  });
});

describe('pen mode', () => {
  it('turns on at the first pen contact; then a finger only pans and zooms', () => {
    const { policy, session, take, wait } = setup();
    expect(session.penMode).toBe(false);
    policy.down(pen(10, 10));
    policy.up(pen(10, 10));
    expect(session.penMode).toBe(true);
    take();
    wait(PALM_MS);
    // A tap does not draw.
    expect(policy.down(finger(1, 40, 40))).toBe('held');
    policy.up(finger(1, 40, 40));
    // A long press does nothing.
    policy.down(finger(2, 40, 40));
    wait(LONG_PRESS_MS * 2);
    policy.up(finger(2, 40, 40));
    expect(take()).toEqual([]);
    // A drag pans.
    policy.down(finger(3, 40, 40));
    policy.move(finger(3, 60, 40));
    policy.up(finger(3, 60, 40));
    expect(take()).toEqual(['down touch#3 40,40 navigate', 'move touch#3 60,40 navigate', 'up touch#3 60,40 navigate']);
  });

  it('two fingers pinch (navigate)', () => {
    const { policy, take, wait } = setup();
    policy.down(pen(10, 10));
    policy.up(pen(10, 10));
    wait(PALM_MS);
    take();
    policy.down(finger(1, 100, 100));
    policy.down(finger(2, 200, 100));
    policy.move(finger(1, 90, 100));
    policy.move(finger(2, 210, 100));
    policy.up(finger(1, 90, 100));
    policy.up(finger(2, 210, 100));
    expect(take()).toEqual([
      'down touch#1 100,100 navigate',
      'down touch#2 200,100 navigate',
      'move touch#1 90,100 navigate',
      'move touch#2 210,100 navigate',
      'up touch#1 90,100 navigate',
      'up touch#2 210,100 navigate',
    ]);
  });

  it('the user can turn it off: fingers draw again until the pen touches down again', () => {
    const { policy, session, take, wait } = setup();
    policy.down(pen(10, 10));
    policy.up(pen(10, 10));
    wait(PALM_MS);
    session.turnOffPenMode();
    take();
    policy.down(finger(1, 40, 40));
    policy.up(finger(1, 40, 40));
    expect(take()).toEqual(['down touch#1 40,40 tools', 'up touch#1 40,40 tools']);
    policy.down(pen(10, 10));
    expect(session.penMode).toBe(true);
  });

  it('pen hover does not turn it on', () => {
    const { policy, session, take } = setup();
    policy.move(pen(5, 5, { button: -1 }));
    expect(take(), 'the same highlight as the mouse').toEqual(['move pen#2 5,5 tools']);
    expect(session.penMode).toBe(false);
  });
});

describe('palm rejection', () => {
  it('a finger that goes down during a pen stroke is ignored until it lifts', () => {
    const { policy, take, wait } = setup();
    policy.down(pen(10, 10));
    policy.move(pen(30, 10));
    take();
    expect(policy.down(finger(1, 200, 200))).toBe('ignored');
    policy.move(finger(1, 250, 200));
    wait(LONG_PRESS_MS * 2);
    policy.move(pen(40, 10));
    policy.up(finger(1, 250, 200));
    policy.up(pen(40, 10));
    expect(take()).toEqual(['move pen#2 40,10 tools', 'up pen#2 40,10 tools']);
  });

  it('for PALM_MS after the last pen event (contact or hover), a new finger is a palm', () => {
    const { policy, wait } = setup();
    policy.down(pen(10, 10));
    policy.up(pen(10, 10));
    wait(PALM_MS - 1);
    expect(policy.down(finger(1, 0, 0))).toBe('ignored');
    policy.up(finger(1, 0, 0));
    policy.move(pen(10, 10, { button: -1 })); // hover
    wait(PALM_MS - 1);
    expect(policy.down(finger(2, 0, 0))).toBe('ignored');
    policy.up(finger(2, 0, 0));
    wait(1);
    expect(policy.down(finger(3, 0, 0))).toBe('held');
  });

  it('a finger that has not moved when the pen touches down is a palm: no tap, no pan, no long press', () => {
    // Without pen mode (the first pen contact), and in pen mode.
    for (const before of [false, true]) {
      const { policy, take, wait } = setup();
      if (before) {
        policy.down(pen(0, 0));
        policy.up(pen(0, 0));
        wait(PALM_MS);
      }
      take();
      policy.down(finger(1, 100, 100));
      wait(100);
      expect(policy.down(pen(10, 10)), 'the palm does not stop the pen press').toBe('held');
      policy.move(finger(1, 140, 100));
      wait(LONG_PRESS_MS);
      policy.up(finger(1, 140, 100));
      expect(take(), `pen mode before: ${before}`).toEqual(['longPress pen#2 10,10']);
    }
  });

  it('a finger that already pans continues when the pen touches down', () => {
    const { policy, take } = setup();
    policy.down(finger(1, 100, 100));
    policy.move(finger(1, 120, 100));
    expect(policy.down(pen(10, 10)), 'with a finger down, the pen goes to the pane at once').toBe('taken');
    policy.move(finger(1, 140, 100));
    expect(take()).toEqual([
      'down touch#1 100,100 tools',
      'move touch#1 120,100 tools',
      'down pen#2 10,10 tools',
      'move touch#1 140,100 tools',
    ]);
  });

  it('is the same on all canvases of the window (one session)', () => {
    const session = new InputSession();
    const clock = fakeClock();
    const pattern = setup(session, clock);
    const view3d = setup(session, clock);
    view3d.policy.down(finger(1, 0, 0));
    pattern.policy.down(pen(10, 10));
    expect(view3d.policy.down(finger(2, 50, 50)), 'pen down on the other canvas').toBe('ignored');
    view3d.policy.move(finger(1, 80, 0));
    view3d.policy.up(finger(1, 80, 0));
    expect(view3d.take(), 'the finger from before the pen is a palm there too').toEqual([]);
  });
});

describe('cancel, reset and pen data', () => {
  it('pointercancel: a held press goes nowhere, a passed one is cancelled', () => {
    const { policy, take, wait } = setup();
    policy.down(finger(1, 0, 0));
    policy.cancel(finger(1, 0, 0));
    wait(LONG_PRESS_MS);
    policy.down(mouse(0, 0));
    policy.cancel(mouse(0, 0));
    policy.cancel(mouse(0, 0)); // lost capture after the cancel
    expect(take()).toEqual(['down mouse#1 0,0 tools', 'cancel mouse#1 0,0 tools']);
  });

  it('reset forgets the pointers and the pen that was down', () => {
    const { policy, take, wait } = setup();
    policy.down(pen(10, 10));
    policy.reset();
    wait(LONG_PRESS_MS);
    expect(take()).toEqual([]);
    wait(PALM_MS);
    expect(policy.down(finger(1, 0, 0)), 'no pen is down now').toBe('held');
  });

  it('a pointer that goes down again without an up cancels its last press', () => {
    const { policy, take } = setup();
    policy.down(mouse(0, 0));
    policy.down(mouse(5, 5));
    expect(take()).toEqual(['down mouse#1 0,0 tools', 'cancel mouse#1 0,0 tools', 'down mouse#1 5,5 tools']);
  });

  it('pressure and tilt go to the pane', () => {
    const { policy, samples } = setup();
    policy.down(pen(10, 10, { pressure: 0.7, tiltX: 30, tiltY: -10 }));
    policy.up(pen(10, 10));
    expect(samples[0]).toMatchObject({ pressure: 0.7, tiltX: 30, tiltY: -10 });
  });
});

describe('finger edit drag (ticket 23)', () => {
  /** The pane has a point at x < 50: a drag from there edits. */
  const onPoint = (p: PointerSample) => p.x < 50;

  it('one finger that drags from a point is route edit, from its first position; the pane is asked once', () => {
    const { policy, take, asked, editWhere } = setup();
    editWhere(onPoint);
    policy.down(finger(1, 10, 10));
    policy.move(finger(1, 15, 10));
    expect(take(), 'held until the slop').toEqual([]);
    policy.move(finger(1, 30, 10));
    policy.move(finger(1, 80, 10)); // over empty canvas now: it still edits
    policy.up(finger(1, 80, 10));
    expect(take()).toEqual(['down touch#1 10,10 edit', 'move touch#1 30,10 edit', 'move touch#1 80,10 edit', 'up touch#1 80,10 edit']);
    expect(asked).toEqual(['touch#1 10,10']);
  });

  it('one finger that drags from empty canvas pans (route tools), also when it moves over a point', () => {
    const { policy, take, asked, editWhere } = setup();
    editWhere(onPoint);
    policy.down(finger(1, 100, 10));
    policy.move(finger(1, 20, 10));
    policy.move(finger(1, 10, 10));
    policy.up(finger(1, 10, 10));
    expect(take()).toEqual(['down touch#1 100,10 tools', 'move touch#1 20,10 tools', 'move touch#1 10,10 tools', 'up touch#1 10,10 tools']);
    expect(asked).toEqual(['touch#1 100,10']);
  });

  it('a tap, a long press and a two-finger press are not drags: the pane is not asked', () => {
    const { policy, take, asked, editWhere, wait } = setup();
    editWhere(onPoint);
    policy.down(finger(1, 10, 10));
    policy.up(finger(1, 12, 10));
    policy.down(finger(2, 10, 10));
    wait(LONG_PRESS_MS);
    policy.up(finger(2, 10, 10));
    policy.down(finger(3, 10, 10));
    policy.down(finger(4, 10, 40));
    policy.move(finger(3, 10, 0));
    expect(take()).toEqual([
      'down touch#1 10,10 tools',
      'up touch#1 12,10 tools',
      'longPress touch#2 10,10',
      'down touch#3 10,10 tools',
      'down touch#4 10,40 tools',
      'move touch#3 10,0 tools',
    ]);
    expect(asked).toEqual([]);
  });

  it('a second finger stops the edit (cancel: the project goes back); then both fingers pan and pinch', () => {
    const { policy, take, editWhere } = setup();
    editWhere(onPoint);
    policy.down(finger(1, 10, 10));
    policy.move(finger(1, 30, 10));
    expect(policy.down(finger(2, 200, 10))).toBe('taken');
    policy.move(finger(1, 20, 10));
    policy.move(finger(2, 210, 10));
    policy.up(finger(1, 20, 10));
    policy.up(finger(2, 210, 10));
    expect(take()).toEqual([
      'down touch#1 10,10 edit',
      'move touch#1 30,10 edit',
      'cancel touch#1 30,10 edit',
      'down touch#1 30,10 tools',
      'down touch#2 200,10 tools',
      'move touch#1 20,10 tools',
      'move touch#2 210,10 tools',
      'up touch#1 20,10 tools',
      'up touch#2 210,10 tools',
    ]);
  });

  it('the pen stops the edit; the finger is then a palm and the pen works as usual', () => {
    const { policy, session, take, editWhere } = setup();
    editWhere(onPoint);
    policy.down(finger(1, 10, 10));
    policy.move(finger(1, 30, 10));
    expect(policy.down(pen(100, 100))).toBe('held');
    expect(session.penMode).toBe(true);
    policy.move(finger(1, 40, 10));
    policy.up(finger(1, 40, 10));
    policy.up(pen(100, 100));
    expect(take()).toEqual([
      'down touch#1 10,10 edit',
      'move touch#1 30,10 edit',
      'cancel touch#1 30,10 edit',
      'down pen#2 100,100 tools',
      'up pen#2 100,100 tools',
    ]);
  });

  it('pen mode: a finger drag on a point pans (navigate); the pane is not asked', () => {
    const { policy, take, asked, editWhere, wait } = setup();
    editWhere(onPoint);
    policy.down(pen(200, 200));
    policy.up(pen(200, 200));
    wait(PALM_MS);
    take();
    policy.down(finger(1, 10, 10));
    policy.move(finger(1, 30, 10));
    policy.up(finger(1, 30, 10));
    expect(take()).toEqual(['down touch#1 10,10 navigate', 'move touch#1 30,10 navigate', 'up touch#1 30,10 navigate']);
    expect(asked).toEqual([]);
  });

  it('the mouse and the pen drag as before (route tools): the pane is not asked', () => {
    const { policy, take, asked, editWhere } = setup();
    editWhere(() => true);
    policy.down(mouse(10, 10));
    policy.move(mouse(30, 10));
    policy.up(mouse(30, 10));
    policy.down(pen(10, 10));
    policy.move(pen(30, 10));
    policy.up(pen(30, 10));
    expect(take()).toEqual([
      'down mouse#1 10,10 tools',
      'move mouse#1 30,10 tools',
      'up mouse#1 30,10 tools',
      'down pen#2 10,10 tools',
      'move pen#2 30,10 tools',
      'up pen#2 30,10 tools',
    ]);
    expect(asked).toEqual([]);
  });
});
