<!--
The elastic of one selected outline segment or internal line (v2 ticket 37), in the Segment
section of the inspector: its length as a share of the edge's, in % (60 to 100; 100: none). The
pattern does not change; the cloth takes the elastic's length in the 3D view. The fold line of a
folded piece is not an edge: no field.
-->
<script lang="ts">
  import { num, t } from '../i18n/i18n.svelte.js';
  import { NumberField, Prop } from '@toile/ui';
  import type { Editor } from '../editor.svelte.js';
  import type { PointId } from '../generated/toile_web.js';
  import { elasticOf } from './elastic.js';

  let { editor, segment }: { editor: Editor; segment: PointId } = $props();

  const elastic = $derived(elasticOf(editor, segment));
  const percent = $derived(Math.round((elastic?.ratio ?? 1) * 1000) / 10);
</script>

{#if elastic}
  <Prop label={t('elastic.title')}>
    <NumberField
      aria-label={t('elastic.label')}
      unit="%"
      min={60}
      max={100}
      step={1}
      precision={1}
      bind:value={() => percent, (value) => editor.setElastic(elastic.target, value / 100)}
    />
  </Prop>
  <p class="caption tl-muted" data-testid="elastic-length">
    {percent < 100 ? t('elastic.cut', { length: num(elastic.length * elastic.ratio, 0) }) : t('elastic.none')}
  </p>
{/if}

<style>
  .caption {
    margin: 0;
  }
</style>
