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
  import { Tooltip, mergeProps } from 'bits-ui';
  import type { TriggerProps } from '../types.js';

  interface Props {
    text: string;
    shortcut?: string;
    side?: 'top' | 'right' | 'bottom' | 'left';
    disabled?: boolean;
    trigger: Snippet<[TriggerProps]>;
  }
  let { text, shortcut, side = 'bottom', disabled = false, trigger }: Props = $props();

  /** The long press of the design system (Input: 500 ms, 8 px). */
  const LONG_PRESS_MS = 500;
  const TOLERANCE = 8;

  let open = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let start = { id: -1, x: 0, y: 0 };
  /** The long press showed the tooltip: the click that comes at the lift does not press the control. */
  let shown = false;

  function cancel() {
    clearTimeout(timer);
    timer = undefined;
  }

  const longPress: TriggerProps = {
    onpointerdown: (event: PointerEvent) => {
      cancel();
      shown = false;
      if (disabled || event.pointerType === 'mouse' || !event.isPrimary) return;
      start = { id: event.pointerId, x: event.clientX, y: event.clientY };
      timer = setTimeout(() => {
        timer = undefined;
        shown = true;
        open = true;
      }, LONG_PRESS_MS);
    },
    onpointermove: (event: PointerEvent) => {
      if (timer && event.pointerId === start.id && Math.hypot(event.clientX - start.x, event.clientY - start.y) > TOLERANCE) cancel();
    },
    onpointerup: cancel,
    onpointercancel: () => {
      cancel();
      shown = false;
    },
    // Before the control's own click handler (Svelte delegates those to the root).
    onclickcapture: (event: MouseEvent) => {
      if (!shown) return;
      shown = false;
      event.preventDefault();
      event.stopPropagation();
    },
    // A browser can open its own menu on a long press (Chromium on touch screens).
    oncontextmenu: (event: MouseEvent) => {
      if (timer || shown) event.preventDefault();
    },
  };
</script>

<Tooltip.Root bind:open {disabled}>
  <Tooltip.Trigger>
    {#snippet child({ props })}
      {@render trigger(mergeProps(props, longPress))}
    {/snippet}
  </Tooltip.Trigger>
  <Tooltip.Portal>
    <Tooltip.Content class="tl-tooltip" {side} sideOffset={6} collisionPadding={8}>
      <span>{text}</span>
      {#if shortcut}<kbd class="tl-kbd">{shortcut}</kbd>{/if}
    </Tooltip.Content>
  </Tooltip.Portal>
</Tooltip.Root>
