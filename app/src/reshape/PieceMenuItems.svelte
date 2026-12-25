<!--
Duplicate, mirror and rotate (v2 ticket 28): the same items in the Edit menu, the context menu of
the pieces list and the context menu of the 2D canvas. Each is one undo step.
-->
<script lang="ts">
  import Copy from '@lucide/svelte/icons/copy';
  import FlipHorizontal from '@lucide/svelte/icons/flip-horizontal';
  import FlipVertical from '@lucide/svelte/icons/flip-vertical';
  import RotateCcw from '@lucide/svelte/icons/rotate-ccw';
  import RotateCw from '@lucide/svelte/icons/rotate-cw';
  import { MenuItem } from '@toile/ui';
  import type { Editor } from '../editor.svelte.js';
  import type { PieceId } from '../generated/toile_web.js';
  import { t } from '../i18n/i18n.svelte.js';
  import { modShortcutLabel, shiftShortcutLabel } from '../shortcuts.js';

  let { editor, pieces }: { editor: Editor; pieces: PieceId[] } = $props();
  const disabled = $derived(pieces.length === 0);
</script>

<MenuItem label={t('reshape.duplicate')} icon={Copy} shortcut={modShortcutLabel('D')} {disabled} onSelect={() => editor.duplicate(pieces)} />
<MenuItem
  label={t('reshape.mirrorHorizontal')}
  icon={FlipHorizontal}
  shortcut={shiftShortcutLabel('H')}
  {disabled}
  onSelect={() => editor.mirror('horizontal', pieces)}
/>
<MenuItem
  label={t('reshape.mirrorVertical')}
  icon={FlipVertical}
  shortcut={shiftShortcutLabel('T')}
  {disabled}
  onSelect={() => editor.mirror('vertical', pieces)}
/>
<MenuItem label={t('reshape.rotateRight')} icon={RotateCw} shortcut={shiftShortcutLabel('R')} {disabled} onSelect={() => editor.rotate(90, pieces)} />
<MenuItem label={t('reshape.rotateLeft')} icon={RotateCcw} {disabled} onSelect={() => editor.rotate(-90, pieces)} />
