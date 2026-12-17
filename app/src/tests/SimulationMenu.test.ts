import { describe, expect, it } from 'vitest';
import { render, screen, within } from '@testing-library/svelte';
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
    .find((el) => el.textContent?.trim() === 'Collide cloth with cloth');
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
  it('is on in a new project; each change is one undo step', async () => {
    const { engine, user } = await setup();
    flushSync();
    await user.click(screen.getByRole('button', { name: 'Simulation' }));
    const item = await collideItem();
    expect(item.getAttribute('aria-checked')).toBe('true');
    await user.click(item);
    expect(engine.snapshot!.project!.clothCollision).toBe(false);
    expect(engine.snapshot!.undo).toBe('undo.changeClothCollision');
    await user.click(screen.getByRole('button', { name: 'Simulation' }));
    const off = await collideItem();
    expect(off.getAttribute('aria-checked')).toBe('false');
    engine.dispatch({ type: 'undo' });
    expect(engine.snapshot!.project!.clothCollision).toBe(true);
  });
});
