<!--
@component
A small panel that opens from a button and stays open while the person works in it (Settings). It
is not modal: Escape, a tap outside or the button closes it, and the focus goes back to the button.
Put labelled rows of controls in it (SegmentedControl, Toggle, a short note). `label` names the
panel for screen readers. The trigger snippet gets the props to spread on its button.

    <Popover label="Settings" align="end">
      {#snippet trigger(props)}<IconButton {...props} icon={Settings} label="Settings" />{/snippet}
      …
    </Popover>
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { Popover } from 'bits-ui';
  import type { TriggerProps } from '../types.js';

  interface Props {
    open?: boolean;
    /** Accessible name of the panel: "Settings". */
    label: string;
    trigger: Snippet<[TriggerProps]>;
    align?: 'start' | 'center' | 'end';
    side?: 'top' | 'right' | 'bottom' | 'left';
    class?: string;
    children: Snippet;
  }
  let { open = $bindable(false), label, trigger, align = 'start', side = 'bottom', class: cls, children }: Props = $props();
</script>

<Popover.Root bind:open>
  <Popover.Trigger>
    {#snippet child({ props })}
      {@render trigger(props)}
    {/snippet}
  </Popover.Trigger>
  <Popover.Portal>
    <Popover.Content class={['tl-popover', cls]} strategy="fixed" aria-label={label} {align} {side} sideOffset={4} collisionPadding={8}>
      {@render children()}
    </Popover.Content>
  </Popover.Portal>
</Popover.Root>
