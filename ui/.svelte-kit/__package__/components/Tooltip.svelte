<!--
@component
The name of a control, and its shortcut, on hover or keyboard focus. Write the command name, or one
STE sentence. The trigger snippet gets the props to spread on the element.

    <Tooltip text="Add a notch" shortcut="N">
      {#snippet trigger(props)}<Button {...props}>…</Button>{/snippet}
    </Tooltip>
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { Tooltip } from 'bits-ui';
  import type { TriggerProps } from '../types.js';

  interface Props {
    text: string;
    shortcut?: string;
    side?: 'top' | 'right' | 'bottom' | 'left';
    disabled?: boolean;
    trigger: Snippet<[TriggerProps]>;
  }
  let { text, shortcut, side = 'bottom', disabled = false, trigger }: Props = $props();
</script>

<Tooltip.Root {disabled}>
  <Tooltip.Trigger>
    {#snippet child({ props })}
      {@render trigger(props)}
    {/snippet}
  </Tooltip.Trigger>
  <Tooltip.Portal>
    <Tooltip.Content class="tl-tooltip" {side} sideOffset={6} collisionPadding={8}>
      <span>{text}</span>
      {#if shortcut}<kbd class="tl-kbd">{shortcut}</kbd>{/if}
    </Tooltip.Content>
  </Tooltip.Portal>
</Tooltip.Root>
