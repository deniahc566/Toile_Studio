<!--
The piece actions in the inspector (v2 ticket 28): Duplicate, Mirror, and Rotate by an angle that
the person types.
-->
<script lang="ts">
  import Copy from '@lucide/svelte/icons/copy';
  import FlipHorizontal from '@lucide/svelte/icons/flip-horizontal';
  import FlipVertical from '@lucide/svelte/icons/flip-vertical';
  import RotateCw from '@lucide/svelte/icons/rotate-cw';
  import { Button, NumberField, Prop } from '@toile/ui';
  import type { Editor } from '../editor.svelte.js';
  import { t } from '../i18n/i18n.svelte.js';

  let { editor }: { editor: Editor } = $props();

  let angle = $state(90);
</script>

<div class="actions">
  <Button icon={Copy} onclick={() => editor.duplicate()}>{t('reshape.duplicate')}</Button>
  <Button icon={FlipHorizontal} onclick={() => editor.mirror('horizontal')}>{t('reshape.mirrorHorizontal')}</Button>
  <Button icon={FlipVertical} onclick={() => editor.mirror('vertical')}>{t('reshape.mirrorVertical')}</Button>
</div>
<Prop label={t('reshape.rotateBy')}>
  <NumberField unit="°" step={5} precision={1} min={-360} max={360} aria-label={t('reshape.rotateBy')} bind:value={angle} />
</Prop>
<div class="actions">
  <Button icon={RotateCw} onclick={() => editor.rotate(angle)}>{t('reshape.rotateApply')}</Button>
</div>
<p class="caption">{t('reshape.rotateHint')}</p>

<style>
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--tl-gap-target);
    padding-top: var(--space-1);
  }
  .caption {
    margin: 0;
    padding-top: var(--space-1);
    color: var(--ink-muted);
  }
</style>
