<!-- The Edit menu of the menu bar: undo, redo and delete. The keys are in Editor.keydown. -->
<script lang="ts">
  import Redo2 from '@lucide/svelte/icons/redo-2';
  import Trash2 from '@lucide/svelte/icons/trash-2';
  import Undo2 from '@lucide/svelte/icons/undo-2';
  import { Menu, MenuItem, MenuSeparator } from '@toile/ui';
  import type { Editor } from './editor.svelte.js';
  import { engineText, t } from './i18n/i18n.svelte.js';
  import { lowerFirst } from './format.js';
  import { deleteShortcutLabel, modShiftShortcutLabel, modShortcutLabel } from './shortcuts.js';

  let { editor }: { editor: Editor } = $props();
</script>

<Menu label={t('menu.edit')}>
  {#snippet trigger(props)}
    <button {...props} type="button" class="tl-btn tl-btn--ghost">{t('menu.edit')}</button>
  {/snippet}
  <MenuItem
    label={editor.undoLabel ? t('history.undoAction', { action: lowerFirst(engineText({ key: editor.undoLabel })) }) : t('history.undo')}
    icon={Undo2}
    shortcut={modShortcutLabel('Z')}
    disabled={!editor.canUndo}
    onSelect={() => editor.undo()}
  />
  <MenuItem
    label={editor.redoLabel ? t('history.redoAction', { action: lowerFirst(engineText({ key: editor.redoLabel })) }) : t('history.redo')}
    icon={Redo2}
    shortcut={modShiftShortcutLabel('Z')}
    disabled={!editor.canRedo}
    onSelect={() => editor.redo()}
  />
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
