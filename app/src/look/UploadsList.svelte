<!--
The uploads of the project (v2 ticket 11): its images, each with its size and Delete image (which
takes its prints and logos too), and the size of all of them of the project's limit (16 MB).
`upload`: an "Upload image" button that only adds an image (the Uploads tab of the library); a
print or a logo of it comes from the Prints tab. The inspector's print section shows the list in a
details element (`collapsed`).
-->
<script lang="ts">
  import ImageUp from '@lucide/svelte/icons/image-up';
  import Trash from '@lucide/svelte/icons/trash-2';
  import { Button, IconButton, toast } from '@toile/ui';
  import type { EngineStore } from '../engine.svelte.js';
  import { imageLimits } from '../generated/toile_web.js';
  import { errorText, num, t } from '../i18n/i18n.svelte.js';
  import { megabytes, prepareUpload } from './uploads.js';

  let { engine, upload = false, collapsed = false }: { engine: EngineStore; upload?: boolean; collapsed?: boolean } = $props();

  const project = $derived(engine.snapshot?.project ?? null);
  const images = $derived(project?.images ?? []);
  let maxProject = 0;
  let maxImage = 0;
  function limits() {
    if (maxProject === 0) ({ maxProjectBytes: maxProject, maxImageBytes: maxImage } = imageLimits());
    return { maxProject, maxImage };
  }
  const summary = $derived(
    t('uploads.title', { used: num(megabytes(project?.imageBytes ?? 0), 1), max: num(megabytes(limits().maxProject), 0) }),
  );

  let input: HTMLInputElement | undefined = $state();
  let busy = $state(false);

  async function add() {
    const file = input?.files?.[0];
    if (input) input.value = '';
    if (!file) return;
    busy = true;
    try {
      const prepared = await prepareUpload(file, limits().maxImage, t('uploads.image'));
      engine.dispatch({ type: 'addImage', name: prepared.name, bytes: prepared.bytes });
    } catch (error) {
      toast(errorText(error, 'uploads.failed'), { tone: 'danger' });
    } finally {
      busy = false;
    }
  }
</script>

{#snippet list()}
  <ul class="uploads__list">
    {#each images as image (image.id)}
      <li>
        <span class="uploads__name">{image.name}</span>
        <span>{t('uploads.size', { size: num(megabytes(image.bytes), 1), width: image.width, height: image.height })}</span>
        <IconButton icon={Trash} label={t('uploads.delete', { name: image.name })} onclick={() => engine.dispatch({ type: 'deleteImage', image: image.id })} />
      </li>
    {/each}
  </ul>
{/snippet}

{#if project}
  <div class="uploads" data-testid="uploads">
    {#if upload}
      <div class="tl-section__actions">
        <Button icon={ImageUp} disabled={busy} onclick={() => input?.click()}>{t('uploads.upload')}</Button>
      </div>
      <input bind:this={input} type="file" accept="image/*" hidden onchange={add} data-testid="upload-file-input" />
    {/if}
    {#if images.length === 0}
      {#if upload}<p class="note">{t('uploads.empty')}</p>{/if}
    {:else if collapsed}
      <details>
        <summary>{summary}</summary>
        {@render list()}
      </details>
    {:else}
      <p class="note">{summary}</p>
      {@render list()}
    {/if}
  </div>
{/if}

<style>
  .uploads {
    padding-top: var(--space-2);
    color: var(--ink-muted);
  }
  .note {
    margin: 0;
    padding-top: var(--space-1);
  }
  summary {
    cursor: pointer;
    color: var(--ink);
  }
  .uploads__list {
    margin: var(--space-1) 0 0;
    padding: 0;
    list-style: none;
  }
  .uploads__list li {
    display: grid;
    grid-template-columns: 1fr auto auto;
    align-items: center;
    gap: var(--space-2);
  }
  .uploads__name {
    overflow: hidden;
    color: var(--ink);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
