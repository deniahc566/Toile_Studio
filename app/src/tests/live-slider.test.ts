import { describe, expect, it } from 'vitest';
import type { Command } from '../generated/toile_web.js';
import { LiveSlider } from '../studio/live-slider.js';

function setup(refuse = false) {
  const sent: string[] = [];
  const coarse: boolean[] = [];
  const name = (command: Command) => ('value' in command ? `${command.type} ${JSON.stringify(command.value)}` : command.type);
  const slider = new LiveSlider({
    dispatch: (command) => {
      sent.push(name(command));
      return !refuse;
    },
    tryDispatch: (command) => {
      sent.push(`live ${name(command)}`);
      return true;
    },
    setCoarse: (on) => coarse.push(on),
  });
  return { slider, sent, coarse };
}

const length = (value: number): Command => ({ type: 'setDesignOption', design: 1, option: 'length', value });

describe('LiveSlider (v2 ticket 04)', () => {
  it('makes a drag one gesture on coarse meshes, and the fine meshes come back at the end', () => {
    const { slider, sent, coarse } = setup();
    slider.input(length(61));
    expect(slider.moving).toBe(true);
    slider.input(length(62));
    slider.input(null);
    slider.commit(null);
    expect(slider.moving).toBe(false);
    expect(sent).toEqual([
      'beginGesture',
      `live setDesignOption 61`,
      `live setDesignOption 62`,
      'commitGesture',
    ]);
    expect(coarse).toEqual([true, false]);
  });

  it('sends a key press (no move before) as one command, without coarse meshes', () => {
    const { slider, sent, coarse } = setup();
    slider.commit(length(63));
    slider.commit(null);
    expect(sent).toEqual([`setDesignOption 63`]);
    expect(coarse).toEqual([]);
  });

  it('starts nothing when the value did not change or the engine refuses the gesture', () => {
    const quiet = setup();
    quiet.slider.input(null);
    expect(quiet.sent).toEqual([]);
    const refused = setup(true);
    refused.slider.input(length(61));
    expect(refused.slider.moving).toBe(false);
    expect(refused.coarse).toEqual([]);
  });
});
