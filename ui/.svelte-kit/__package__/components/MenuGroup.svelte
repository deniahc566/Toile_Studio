<!--
@component
Items under a small heading in a menu: "Export as".
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { DropdownMenu } from 'bits-ui';

  let { label, children }: { label: string; children: Snippet } = $props();
</script>

<DropdownMenu.Group>
  <DropdownMenu.GroupHeading class="tl-menu__group">{label}</DropdownMenu.GroupHeading>
  {@render children()}
</DropdownMenu.Group>
