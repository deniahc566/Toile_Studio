<!--
@component
A command in a Menu or a ContextMenu that opens a list of more commands: "Fabric". Put MenuItem,
MenuGroup and MenuSeparator in it. The Right arrow (or Enter) opens it, the Left arrow or Escape
closes it, and the arrows move in it.

    <MenuSub label="Fabric">
      <MenuItem label="Denim" onSelect={useDenim} />
    </MenuSub>
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import { DropdownMenu } from 'bits-ui';
  import type { IconComponent } from '../types.js';

  interface Props {
    label: string;
    icon?: IconComponent;
    disabled?: boolean;
    children: Snippet;
  }
  let { label, icon: Icon, disabled = false, children }: Props = $props();
</script>

<DropdownMenu.Sub>
  <DropdownMenu.SubTrigger class="tl-menu__item" textValue={label} {disabled}>
    <span class="tl-menu__check">{#if Icon}<Icon class="tl-icon" aria-hidden="true" />{/if}</span>
    <span class="tl-menu__text">{label}</span>
    <ChevronRight class="tl-icon tl-menu__more" aria-hidden="true" />
  </DropdownMenu.SubTrigger>
  <DropdownMenu.Portal>
    <DropdownMenu.SubContent class="tl-menu" strategy="fixed" collisionPadding={8}>
      {@render children()}
    </DropdownMenu.SubContent>
  </DropdownMenu.Portal>
</DropdownMenu.Sub>
