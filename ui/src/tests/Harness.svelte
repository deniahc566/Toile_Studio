<!-- Test wrapper: components that use tooltips need a ToileProvider. -->
<script lang="ts">
  import type { Component } from 'svelte';
  import ToileProvider from '../lib/components/ToileProvider.svelte';

  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  let { component: C, props = {} }: { component: Component<any>; props?: Record<string, unknown> } = $props();
</script>

<ToileProvider toaster={false}>
  <C {...props} />
  <input aria-label="Text" />
</ToileProvider>
