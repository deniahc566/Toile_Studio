<!-- Undo and redo buttons for the top bar (also in the Edit menu, with the change they revert). -->
<script lang="ts">
  import Redo2 from '@lucide/svelte/icons/redo-2';
  import Undo2 from '@lucide/svelte/icons/undo-2';
  import { IconButton } from '@toile/ui';
  import type { Editor } from './editor.svelte.js';
  import { modShiftShortcutLabel, modShortcutLabel } from './shortcuts.js';
  import { t } from './i18n/i18n.svelte.js';

  let { editor }: { editor: Editor } = $props();
</script>

<div class="history">
  <IconButton icon={Undo2} label={t('history.undo')} shortcut={modShortcutLabel('Z')} disabled={!editor.canUndo} onclick={() => editor.undo()} />
  <IconButton icon={Redo2} label={t('history.redo')} shortcut={modShiftShortcutLabel('Z')} disabled={!editor.canRedo} onclick={() => editor.redo()} />
</div>

<style>
  /* Undo and Redo side by side, never wrapped (the header is one row), 8 px apart at touch density. */
  .history {
    display: flex;
    flex: none;
    gap: var(--tl-gap-target);
  }
</style>
