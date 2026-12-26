<!--
Interfacing (v2 ticket 27) in the inspector: of the selected pieces, or, with `segment`, of a strip
along that outline edge of `pieces[0]`, with its width (mm). Each change is one undo step.
-->
<script lang="ts">
  import { NumberField, Prop, Select } from '@toile/ui';
  import type { Editor } from '../editor.svelte.js';
  import { stripWidths, type PieceSnapshot, type PointId } from '../generated/toile_web.js';
  import { t } from '../i18n/i18n.svelte.js';
  import { common } from '../pieces.js';
  import { NEW_STRIP, NONE, stripAt, weightItems, weightOf } from './interfacing.js';

  let { editor, pieces, segment }: { editor: Editor; pieces: PieceSnapshot[]; segment?: PointId } = $props();

  const [minWidth, maxWidth] = stripWidths();

  const strip = $derived(segment === undefined ? null : stripAt(pieces[0], segment));
  /** Undefined: the pieces differ. */
  const value = $derived(segment === undefined ? common(pieces, (p) => p.interfacing ?? NONE) : (strip?.weight ?? NONE));
  /** The template's interfacing that the 3D view does not drape. */
  const patternOnly = $derived(
    segment === undefined ? pieces.some((p) => p.interfacingNotDraped && p.interfacing) : !!strip?.notDraped,
  );

  function choose(chosen: string) {
    if (segment === undefined) {
      editor.setInterfacing(
        pieces.map((p) => p.id),
        weightOf(chosen),
      );
    } else {
      editor.setEdgeInterfacing(segment, strip?.width ?? NEW_STRIP, weightOf(chosen));
    }
  }
</script>

<Prop label={t(segment === undefined ? 'interfacing.title' : 'interfacing.edge')}>
  <Select items={weightItems()} value={value ?? ''} placeholder={t('interfacing.differ')} onchange={choose} />
</Prop>
{#if strip && segment !== undefined}
  <Prop label={t('interfacing.width')}>
    <NumberField
      aria-label={t('interfacing.widthLabel')}
      unit="mm"
      min={minWidth}
      max={maxWidth}
      step={5}
      precision={0}
      bind:value={() => strip?.width ?? NEW_STRIP, (width) => editor.setEdgeInterfacing(segment, width, strip?.weight ?? null)}
    />
  </Prop>
{/if}
{#if patternOnly}
  <p class="hint">{t('interfacing.patternOnly')}</p>
{/if}

<style>
  .hint {
    margin: 0;
    color: var(--ink-muted);
  }
</style>
