<!--
@component
The panel at the right that shows the properties of the selection, in InspectorSection blocks.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';

  let { label = 'Properties', children, class: cls }: { label?: string; children?: Snippet; class?: string } = $props();
</script>

<aside class={['tl-inspector', cls]} aria-label={label}>
  {@render children?.()}
</aside>
