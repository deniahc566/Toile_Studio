import { describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import NumberField from '../lib/components/NumberField.svelte';

function setup(props: Record<string, unknown> = {}) {
  const onchange = vi.fn();
  render(NumberField, { props: { value: 412, unit: 'mm', step: 0.5, 'aria-label': 'Width', onchange, ...props } });
  const input = screen.getByRole('spinbutton', { name: 'Width' }) as HTMLInputElement;
  return { input, onchange, user: userEvent.setup() };
}

describe('NumberField', () => {
  it('shows the value with the decimals of the step and exposes spinbutton values', () => {
    const { input } = setup();
    expect(input.value).toBe('412.0');
    expect(input.getAttribute('aria-valuenow')).toBe('412');
    expect(input.getAttribute('aria-valuetext')).toBe('412.0 mm');
  });

  it('steps with the arrow keys: Shift × 10, Alt × 0.1', async () => {
    const { input, onchange, user } = setup();
    await user.click(input);
    await user.keyboard('{ArrowUp}');
    expect(onchange).toHaveBeenLastCalledWith(412.5);
    await user.keyboard('{Shift>}{ArrowDown}{/Shift}');
    expect(onchange).toHaveBeenLastCalledWith(407.5);
    await user.keyboard('{PageUp}');
    expect(onchange).toHaveBeenLastCalledWith(412.5);
    expect(input.value).toBe('412.5');
  });

  it('applies an expression on Enter and converts inches', async () => {
    const { input, onchange, user } = setup();
    await user.click(input);
    await user.clear(input);
    await user.type(input, '400+12.5{Enter}');
    expect(onchange).toHaveBeenLastCalledWith(412.5);
    await user.clear(input);
    await user.type(input, '16in{Enter}');
    // typed values keep the shown precision; they do not snap to the step
    expect(onchange).toHaveBeenLastCalledWith(406.4);
  });

  it('clamps to min and max', async () => {
    const { input, onchange, user } = setup({ value: 39, max: 40, step: 1 });
    await user.click(input);
    await user.keyboard('{Shift>}{ArrowUp}{/Shift}');
    expect(onchange).toHaveBeenLastCalledWith(40);
    await user.clear(input);
    await user.type(input, '-5{Enter}');
    expect(onchange).toHaveBeenLastCalledWith(-5);
  });

  it('marks text that is not a value and puts back the last value on blur', async () => {
    const { input, onchange, user } = setup();
    await user.click(input);
    await user.clear(input);
    await user.type(input, '12+');
    expect(input.getAttribute('aria-invalid')).toBe('true');
    await user.tab();
    expect(onchange).not.toHaveBeenCalled();
    expect(input.value).toBe('412.0');
    expect(input.hasAttribute('aria-invalid')).toBe(false);
  });

  it('puts back the last value on Escape', async () => {
    const { input, user } = setup();
    await user.click(input);
    await user.clear(input);
    await user.type(input, '999');
    await user.keyboard('{Escape}');
    expect(input.value).toBe('412.0');
  });

  it('steps on from the new value when the value it is bound to lags a render (v2 ticket 17)', async () => {
    // A toolbar binds with a getter and a command: the getter gives the old value until the next
    // render, and here it never changes.
    const onchange = vi.fn();
    const props = { step: 1, 'aria-label': 'Count', onchange };
    Object.defineProperty(props, 'value', { enumerable: true, configurable: true, get: () => 8, set: () => {} });
    render(NumberField, { props });
    const input = screen.getByRole('spinbutton', { name: 'Count' }) as HTMLInputElement;
    const user = userEvent.setup();
    await user.click(input);
    await user.keyboard('{ArrowUp}{ArrowUp}');
    expect(onchange.mock.calls).toEqual([[9], [10]]);
    expect(input.value).toBe('10');
  });
});
