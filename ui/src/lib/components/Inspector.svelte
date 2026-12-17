<!--
@component
The panel at the right that shows the properties of the selection, in InspectorSection blocks.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { getUiText } from '../context.js';

  let { label, children, class: cls }: { label?: string; children?: Snippet; class?: string } = $props();
  const ui = getUiText();
</script>

<aside class={['tl-inspector', cls]} aria-label={label ?? ui.text('ui.properties')}>
  {@render children?.()}
</aside>
