<script lang="ts">
  import type { SVGAttributes } from 'svelte/elements';
  import { toolIconNodes, type IconNode, type ToolIconName } from './tool-icons.js';

  type Props = Omit<SVGAttributes<SVGSVGElement>, 'name'> & { name: ToolIconName };
  let { name, class: cls, ...rest }: Props = $props();

  const nodes = $derived(toolIconNodes[name] as IconNode);
  const labelled = $derived(Boolean(rest['aria-label'] || rest['aria-labelledby']));
</script>

<svg
  xmlns="http://www.w3.org/2000/svg"
  viewBox="0 0 24 24"
  width="24"
  height="24"
  fill="none"
  stroke="currentColor"
  stroke-width="1.5"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden={labelled ? undefined : 'true'}
  role={labelled ? 'img' : undefined}
  class={['tl-icon', cls]}
  {...rest}
>
  {#each nodes as [tag, attrs], i (i)}
    <svelte:element this={tag} {...attrs} />
  {/each}
</svg>
