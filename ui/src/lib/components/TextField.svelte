<!--
@component
One line of text: a name, a search. `help` says what is valid; `error` replaces it and marks the field.
`icon` shows before the text (the Select's search field).
-->
<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements';
  import TriangleAlert from '@lucide/svelte/icons/triangle-exclamation-point';
  import { getPropContext } from '../context.js';
  import type { IconComponent } from '../types.js';

  interface Props extends Omit<HTMLInputAttributes, 'value'> {
    value?: string;
    label?: string;
    help?: string;
    /** STE sentence that says what is wrong and what to do: "The name is empty. Type a name." */
    error?: string;
    /** An icon before the text (decorative). */
    icon?: IconComponent;
  }
  let { value = $bindable(''), label, help, error, icon: Icon, id, class: cls, ...rest }: Props = $props();

  const uid = $props.id();
  const inputId = $derived(id ?? `${uid}-input`);
  const noteId = `${uid}-note`;
  const prop = getPropContext();
</script>

<div class={['tl-control', cls]}>
  {#if label}<label class="tl-label" for={inputId}>{label}</label>{/if}
  <div class={['tl-field', error && 'tl-field--invalid']}>
    {#if Icon}<Icon class="tl-icon" aria-hidden="true" />{/if}
    <input
      id={inputId}
      type="text"
      bind:value
      aria-invalid={error ? true : undefined}
      aria-describedby={error || help ? noteId : undefined}
      aria-labelledby={!label && !rest['aria-label'] && prop ? prop.labelId : undefined}
      {...rest}
    />
  </div>
  {#if error}
    <p class="tl-help tl-help--danger" id={noteId}><TriangleAlert class="tl-icon" aria-hidden="true" />{error}</p>
  {:else if help}
    <p class="tl-help" id={noteId}>{help}</p>
  {/if}
</div>
