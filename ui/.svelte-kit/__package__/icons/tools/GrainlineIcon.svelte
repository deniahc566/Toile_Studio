<script lang="ts">
  import type { SVGAttributes } from 'svelte/elements';
  import ToolIcon from '../ToolIcon.svelte';

  let props: Omit<SVGAttributes<SVGSVGElement>, 'name'> = $props();
</script>

<ToolIcon name="grainline" {...props} />
