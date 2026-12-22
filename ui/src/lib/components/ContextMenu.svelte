<!--
@component
Commands for the thing under the pointer. Opens on right click, on long press (500 ms) with a finger
or Apple Pencil, and on Shift + F10 or the Menu key when the area has focus. Put MenuItem in `menu`.
Every command here must also be in the menu bar or the inspector.
One long press path: the `longPress` attachment (Bits UI's own 700 ms touch press is off). Set
`longPress={false}` on an area that sends its own contextmenu event for a long press (a canvas).
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { ContextMenu } from 'bits-ui';
  import { longPress } from '../long-press.js';

  interface Props {
    open?: boolean;
    /** The area that opens the menu. */
    children: Snippet;
    menu: Snippet;
    class?: string;
    disabled?: boolean;
    /** False: the area sends its own contextmenu event for a long press (a canvas with its input rules). Default: true. */
    longPress?: boolean;
  }
  let { open = $bindable(false), children, menu, class: cls, disabled = false, longPress: pressToOpen = true }: Props = $props();

  /** The trigger props without Bits UI's touch long press (its pointer listeners do only that). */
  function withoutTouchTimer(props: Record<string, unknown>) {
    const { onpointerdown: _down, onpointermove: _move, onpointerup: _up, onpointercancel: _cancel, ...rest } = props;
    return rest;
  }

  function openFromKeyboard(e: KeyboardEvent) {
    if (disabled) return;
    if (e.key === 'ContextMenu' || (e.key === 'F10' && e.shiftKey)) {
      e.preventDefault();
      const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
      (e.currentTarget as HTMLElement).dispatchEvent(
        new MouseEvent('contextmenu', {
          bubbles: true,
          cancelable: true,
          clientX: box.left + Math.min(24, box.width / 2),
          clientY: box.top + Math.min(24, box.height / 2),
        }),
      );
    }
  }
</script>

<ContextMenu.Root bind:open>
  <ContextMenu.Trigger {disabled}>
    {#snippet child({ props })}
      <div
        {...withoutTouchTimer(props)}
        class={cls}
        {@attach pressToOpen && longPress(500)}
        onkeydown={openFromKeyboard}
        role="group"
      >
        {@render children()}
      </div>
    {/snippet}
  </ContextMenu.Trigger>
  <ContextMenu.Portal>
    <ContextMenu.Content class="tl-menu" strategy="fixed" collisionPadding={8}>
      {@render menu()}
    </ContextMenu.Content>
  </ContextMenu.Portal>
</ContextMenu.Root>
