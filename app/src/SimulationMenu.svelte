<!-- The Simulation menu of the menu bar (ticket 13): Simulate or pause, and reset. The key is in App. And the project's cloth collision (ticket 46): on, the cloth collides with itself and with its other pieces; off (the default), only with the avatar (faster), and the layers do nothing. -->
<script lang="ts">
  import Pause from '@lucide/svelte/icons/pause';
  import Play from '@lucide/svelte/icons/play';
  import RotateCcw from '@lucide/svelte/icons/rotate-ccw';
  import { Menu, MenuItem, MenuSeparator } from '@toile/ui';
  import type { EngineStore } from './engine.svelte.js';
  import { simulateShortcutLabel, type Simulation } from './viewport/simulation.svelte.js';
  import { t } from './i18n/i18n.svelte.js';

  interface Props {
    simulation: Simulation;
    /** Its project has the cloth collision setting (one undo step). */
    engine: EngineStore;
    /** Something to simulate: a piece on the avatar and a 3D view. */
    available: boolean;
    /** Called before a command (the 3D pane shows in tabs). */
    onCommand?: () => void;
  }
  let { simulation, engine, available, onCommand = () => {} }: Props = $props();
  const project = $derived(engine.snapshot?.project ?? null);
  const clothCollision = $derived(project?.clothCollision === true);
</script>

<Menu label={t('menu.simulation')}>
  {#snippet trigger(props)}
    <button {...props} type="button" class="tl-btn tl-btn--ghost">{t('menu.simulation')}</button>
  {/snippet}
  <MenuItem
    label={t(simulation.running ? 'simulation.pause' : 'simulation.simulate')}
    icon={simulation.running ? Pause : Play}
    shortcut={simulateShortcutLabel()}
    disabled={!available && !simulation.running}
    onSelect={() => {
      onCommand();
      simulation.toggle();
    }}
  />
  <MenuItem
    label={t('simulation.reset')}
    icon={RotateCcw}
    disabled={!simulation.hasCloth}
    onSelect={() => {
      onCommand();
      simulation.reset();
    }}
  />
  <MenuSeparator />
  <MenuItem
    label={t('simulation.clothCollision')}
    hint={t('simulation.clothCollisionHint')}
    checked={clothCollision}
    disabled={!project}
    onSelect={() => engine.dispatch({ type: 'setClothCollision', on: !clothCollision })}
  />
</Menu>
