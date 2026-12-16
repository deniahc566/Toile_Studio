<!--
@component
One line of text: a name, a search. `help` says what is valid; `error` replaces it and marks the field.
-->
<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements';
  import TriangleAlert from '@lucide/svelte/icons/triangle-exclamation-point';
  import { getPropContext } from '../context.js';

  interface Props extends Omit<HTMLInputAttributes, 'value'> {
    value?: string;
    label?: string;
    help?: string;
    /** STE sentence that says what is wrong and what to do: "The name is empty. Type a name." */
    error?: string;
  }
  let { value = $bindable(''), label, help, error, id, class: cls, ...rest }: Props = $props();

  const uid = $props.id();
  const inputId = $derived(id ?? `${uid}-input`);
  const noteId = `${uid}-note`;
  const prop = getPropContext();
</script>

<div class={['tl-control', cls]}>
  {#if label}<label class="tl-label" for={inputId}>{label}</label>{/if}
  <div class={['tl-field', error && 'tl-field--invalid']}>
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
