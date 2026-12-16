<!--
@component
Commands for the thing under the pointer. Opens on right click, on long press (500 ms) with a finger
or Apple Pencil, and on Shift + F10 or the Menu key when the area has focus. Put MenuItem in `menu`.
Every command here must also be in the menu bar or the inspector.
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
  }
  let { open = $bindable(false), children, menu, class: cls, disabled = false }: Props = $props();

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
      <div {...props} class={cls} {@attach longPress(500)} onkeydown={openFromKeyboard} role="group">
        {@render children()}
      </div>
    {/snippet}
  </ContextMenu.Trigger>
  <ContextMenu.Portal>
    <ContextMenu.Content class="tl-menu" collisionPadding={8}>
      {@render menu()}
    </ContextMenu.Content>
  </ContextMenu.Portal>
</ContextMenu.Root>
