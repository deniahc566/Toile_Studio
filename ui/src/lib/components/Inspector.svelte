<!--
@component
The panel at the right that shows the properties of the selection, in InspectorSection blocks.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { getLocale } from '../context.js';
  import { uiText } from '../i18n.js';

  let { label, children, class: cls }: { label?: string; children?: Snippet; class?: string } = $props();
  const locale = getLocale();
</script>

<aside class={['tl-inspector', cls]} aria-label={label ?? uiText(locale(), 'ui.properties')}>
  {@render children?.()}
</aside>
