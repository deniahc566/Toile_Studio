import { describe, expect, it } from 'vitest';
import { render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { createRawSnippet, flushSync } from 'svelte';
import { ToileProvider } from '@toile/ui';
import SimulationMenu from '../SimulationMenu.svelte';
import { EngineStore } from '../engine.svelte.js';
import { openNodeEngine } from './wasm-node.js';

/** The open menu's cloth collision item. jsdom cannot place floating content, so Testing Library sees it as hidden. */
async function collideItem() {
  const menu = within(await screen.findByRole('menu', { hidden: true }));
  const item = menu
    .getAllByRole('menuitemcheckbox', { hidden: true })
    .find((el) => el.getAttribute('aria-label') === 'Collide cloth with cloth');
  expect(item).toBeDefined();
  return item as HTMLElement;
}

/** The menu of a new project; the simulation is a stand-in (this test does not run it). */
async function setup() {
  const engine = new EngineStore();
  await engine.load(async () => openNodeEngine());
  engine.dispatch({ type: 'newProject', name: 'Untitled' });
  const simulation = { running: false, hasCloth: false, toggle() {}, reset() {} };
  render(ToileProvider, {
    props: {
      toaster: false,
      children: createRawSnippet(() => ({ render: () => '<div id="host"></div>' })),
    },
  });
  render(SimulationMenu, {
    props: { simulation: simulation as never, engine, available: false },
    target: document.getElementById('host') as HTMLElement,
  });
  return { engine, user: userEvent.setup() };
}

describe('The cloth collision in the Simulation menu (ticket 46)', () => {
  it('is off in a new project, says what the layers need; each change is one undo step', async () => {
    const { engine, user } = await setup();
    flushSync();
    await user.click(screen.getByRole('button', { name: 'Simulation' }));
    const item = await collideItem();
    expect(item.getAttribute('aria-checked')).toBe('false');
    expect(item.getAttribute('aria-label')).toBe('Collide cloth with cloth');
    const hint = document.getElementById(item.getAttribute('aria-describedby') ?? '');
    expect(hint?.textContent).toBe('The layers push on each other only when this is on.');
    await user.click(item);
    expect(engine.snapshot!.project!.clothCollision).toBe(true);
    expect(engine.snapshot!.undo).toBe('undo.changeClothCollision');
    // The open menu takes the pointer from the page until it is gone: a click before that is lost.
    await waitFor(() => expect(screen.queryByRole('menu', { hidden: true })).toBeNull());
    await user.click(screen.getByRole('button', { name: 'Simulation' }));
    const on = await collideItem();
    expect(on.getAttribute('aria-checked')).toBe('true');
    engine.dispatch({ type: 'undo' });
    expect(engine.snapshot!.project!.clothCollision).toBe(false);
  });
});
