<!-- The Edit menu of the menu bar: undo, redo (of the draft first, ticket 43) and delete. The keys are in Editor.keydown. -->
<script lang="ts">
  import Redo2 from '@lucide/svelte/icons/redo-2';
  import Trash2 from '@lucide/svelte/icons/trash-2';
  import Undo2 from '@lucide/svelte/icons/undo-2';
  import { Menu, MenuItem, MenuSeparator } from '@toile/ui';
  import PieceMenuItems from './reshape/PieceMenuItems.svelte';
  import type { Editor } from './editor.svelte.js';
  import { t } from './i18n/i18n.svelte.js';
  import { deleteShortcutLabel, modShiftShortcutLabel, modShortcutLabel } from './shortcuts.js';

  let { editor }: { editor: Editor } = $props();
</script>

<Menu label={t('menu.edit')}>
  {#snippet trigger(props)}
    <button {...props} type="button" class="tl-btn tl-btn--ghost">{t('menu.edit')}</button>
  {/snippet}
  <MenuItem
    label={editor.undoText}
    icon={Undo2}
    shortcut={modShortcutLabel('Z')}
    disabled={!editor.canUndo}
    onSelect={() => editor.undo()}
  />
  <MenuItem
    label={editor.redoText}
    icon={Redo2}
    shortcut={modShiftShortcutLabel('Z')}
    disabled={!editor.canRedo}
    onSelect={() => editor.redo()}
  />
  <MenuSeparator />
  <PieceMenuItems {editor} pieces={editor.selected} />
  <MenuSeparator />
  <MenuItem
    label={editor.deleteLabel}
    icon={Trash2}
    shortcut={deleteShortcutLabel()}
    danger
    disabled={editor.selected.length === 0 ||
      (editor.selectedSegments.length > 0 && editor.selectedPoints.length === 0 && editor.selectedLines.length === 0)}
    onSelect={() => editor.deleteSelection()}
  />
</Menu>
