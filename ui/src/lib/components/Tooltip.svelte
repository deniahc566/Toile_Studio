<!--
@component
The name of a control, and its shortcut, on hover or keyboard focus, and on a long press with a
finger or the pen (500 ms: there is no hover on touch). A long press shows the tooltip while the
finger stays down and does not press the control. Write the command name, or one STE sentence.
The trigger snippet gets the props to spread on the element.

    <Tooltip text="Add a notch" shortcut="N">
      {#snippet trigger(props)}<Button {...props}>…</Button>{/snippet}
    </Tooltip>
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { createAttachmentKey } from 'svelte/attachments';
  import { Tooltip, mergeProps } from 'bits-ui';
  import { longPress } from '../long-press.js';
  import type { TriggerProps } from '../types.js';

  interface Props {
    text: string;
    shortcut?: string;
    side?: 'top' | 'right' | 'bottom' | 'left';
    disabled?: boolean;
    trigger: Snippet<[TriggerProps]>;
  }
  let { text, shortcut, side = 'bottom', disabled = false, trigger }: Props = $props();

  let open = $state(false);
  /** The long press showed the tooltip: the click that comes at the lift does not press the control. */
  let shown = false;

  // The design system's long press (Input: 500 ms, 8 px; no mouse), with the tooltip for its result.
  const press = longPress(500, 8, () => {
    if (disabled) return;
    shown = true;
    open = true;
  });

  const touch: TriggerProps = {
    [createAttachmentKey()]: press,
    onpointerdown: () => (shown = false),
    onpointercancel: () => (shown = false),
    // Before the control's own click handler (Svelte delegates those to the root).
    onclickcapture: (event: MouseEvent) => {
      if (!shown) return;
      shown = false;
      event.preventDefault();
      event.stopPropagation();
    },
    // A browser can open its own menu on a long press (Chromium on touch screens).
    oncontextmenu: (event: MouseEvent) => {
      if (shown) event.preventDefault();
    },
  };
</script>

<Tooltip.Root bind:open {disabled}>
  <Tooltip.Trigger>
    {#snippet child({ props })}
      {@render trigger(mergeProps(props, touch))}
    {/snippet}
  </Tooltip.Trigger>
  <Tooltip.Portal>
    <!-- Fixed: at its old place after a rotation or a resize, it must not make the page wider. -->
    <Tooltip.Content class="tl-tooltip" strategy="fixed" {side} sideOffset={6} collisionPadding={8}>
      <span>{text}</span>
      {#if shortcut}<kbd class="tl-kbd">{shortcut}</kbd>{/if}
    </Tooltip.Content>
  </Tooltip.Portal>
</Tooltip.Root>
