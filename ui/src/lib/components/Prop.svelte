<!--
@component
One row of the inspector: a label and its control. A NumberField, Select, Slider or TextField in the
row takes the label as its accessible name. `pair` puts two fields side by side: give each an axis
dot and an aria-label ("Width"), and put the unit in the row label ("Size (mm)").
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { setPropContext } from '../context.js';

  let { label, pair = false, children }: { label: string; pair?: boolean; children?: Snippet } = $props();
  const uid = $props.id();
  const labelId = `${uid}-label`;
  setPropContext({ labelId });
</script>

<div class="tl-prop">
  <span class="tl-prop__label" id={labelId}>{label}</span>
  <div class={pair ? 'tl-prop__pair' : 'tl-prop__value'}>
    {@render children?.()}
  </div>
</div>
