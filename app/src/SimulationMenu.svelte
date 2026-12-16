<!-- The Simulation menu of the menu bar (ticket 13): Simulate or pause, and reset. The key is in App. -->
<script lang="ts">
  import Pause from '@lucide/svelte/icons/pause';
  import Play from '@lucide/svelte/icons/play';
  import RotateCcw from '@lucide/svelte/icons/rotate-ccw';
  import { Menu, MenuItem } from '@toile/ui';
  import { simulateShortcutLabel, type Simulation } from './viewport/simulation.svelte.js';

  interface Props {
    simulation: Simulation;
    /** Something to simulate: a piece on the avatar and a 3D view. */
    available: boolean;
    /** Called before a command (the 3D pane shows in tabs). */
    onCommand?: () => void;
  }
  let { simulation, available, onCommand = () => {} }: Props = $props();
</script>

<Menu label="Simulation">
  {#snippet trigger(props)}
    <button {...props} type="button" class="tl-btn tl-btn--ghost">Simulation</button>
  {/snippet}
  <MenuItem
    label={simulation.running ? 'Pause simulation' : 'Simulate'}
    icon={simulation.running ? Pause : Play}
    shortcut={simulateShortcutLabel()}
    disabled={!available && !simulation.running}
    onSelect={() => {
      onCommand();
      simulation.toggle();
    }}
  />
  <MenuItem
    label="Reset simulation"
    icon={RotateCcw}
    disabled={!simulation.hasCloth}
    onSelect={() => {
      onCommand();
      simulation.reset();
    }}
  />
</Menu>
