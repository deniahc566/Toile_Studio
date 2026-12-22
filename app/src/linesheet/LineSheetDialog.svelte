<!--
Export the line sheet (v2 ticket 12): the format (PDF or PNG), then the work (designs without a
drape drape one after the other, then a picture of each design in each colorway) and the buttons
that save the files. Cancel stops it. This code loads when the user asks for it (Studio.svelte).
-->
<script lang="ts">
  import Download from '@lucide/svelte/icons/download';
  import FileText from '@lucide/svelte/icons/file-text';
  import Share from '@lucide/svelte/icons/share';
  import { Button, Dialog, SegmentedControl } from '@toile/ui';
  import { onDestroy, tick, untrack } from 'svelte';
  import { collectionHost, type CollectionApp } from '../collection/host.js';
  import { templateName } from '../design/design.js';
  import { defaultFabricPreset, type DesignSnapshot, type FabricId } from '../generated/toile_web.js';
  import { errorText, locale, t, type MessageKey } from '../i18n/i18n.svelte.js';
  import { mockupFileName } from '../mockup/plan.js';
  import { MockupError } from '../mockup/render.js';
  import { canShare, downloadFiles, shareFiles } from '../mockup/save.js';
  import { makeLineSheet, type LineSheetProgress, type SheetFormat } from './make.js';
  import { sheetEntries } from './plan.js';

  interface Props extends CollectionApp {
    open?: boolean;
    /** The project's name: the collection's. */
    name: string;
  }
  let { open = $bindable(false), engine, viewport, simulation, canSimulate, name }: Props = $props();

  /** In the files' names, in both languages (as "mockups"). */
  const FILE_LABEL = 'line sheet';

  const host = collectionHost(() => ({ engine, viewport, simulation, canSimulate }));

  let format = $state<SheetFormat>('pdf');
  let step = $state<'choose' | 'working' | 'done'>('choose');
  let progress = $state<LineSheetProgress | null>(null);
  let failure = $state<string | null>(null);
  let files = $state.raw<File[]>([]);
  let controller: AbortController | null = null;
  let body: HTMLElement | undefined = $state();

  const shares = $derived(step === 'done' && canShare(files));
  const progressText = $derived(
    progress
      ? t(progress.phase === 'drape' ? 'collection.draping' : 'lineSheet.picture', { done: progress.done + 1, total: progress.total, name: progress.name })
      : t('mockup.waiting'),
  );

  function reset() {
    controller?.abort();
    controller = null;
    files = [];
    failure = null;
    progress = null;
    step = 'choose';
  }

  // Closed (Cancel, Escape, a click outside): the work stops.
  $effect(() => {
    const shown = open;
    untrack(() => {
      if (!shown) reset();
    });
  });
  onDestroy(() => controller?.abort());

  function fabricName(id: FabricId | null): string {
    const fabric = engine.snapshot?.project?.fabrics.find((f) => f.id === id);
    return fabric?.name ?? t(`preset.${defaultFabricPreset()}.name` as MessageKey);
  }

  function detail(design: DesignSnapshot): string {
    const parts = [design.template ? templateName(design.template) : '', design.size?.type === 'chart' ? t('lineSheet.size', { size: design.size.size }) : ''];
    return parts.filter(Boolean).join(' · ');
  }

  async function focusFooter() {
    await tick();
    body?.closest('[role="dialog"]')?.querySelector<HTMLElement>('[data-main]')?.focus();
  }

  async function make(event: Event) {
    event.preventDefault();
    if (step === 'working') return;
    failure = null;
    progress = null;
    const run = new AbortController();
    controller = run;
    step = 'working';
    await focusFooter();
    try {
      const made = await makeLineSheet(
        {
          host,
          format,
          title: name,
          subtitle: t('lineSheet.subtitle', { date: new Intl.DateTimeFormat(locale(), { dateStyle: 'long' }).format(new Date()) }),
          fileLabel: FILE_LABEL,
          noPicture: t('lineSheet.noPicture'),
          page: (page, pages) => t('lineSheet.page', { page, pages }),
          entries: () => sheetEntries(host.designs(), { fabric: fabricName, detail }),
        },
        run.signal,
        (next) => {
          if (controller === run) progress = next;
        },
      );
      run.signal.throwIfAborted();
      files = made;
      step = 'done';
      await focusFooter();
    } catch (error) {
      if (run.signal.aborted) return;
      console.error(error);
      failure = error instanceof MockupError ? t(error.key) : errorText(error, 'mockup.failed');
      step = 'choose';
    } finally {
      if (controller === run) controller = null;
    }
  }

  const zipName = () => mockupFileName(name, [FILE_LABEL], 'zip');
  // Called in the click: the share sheet needs it.
  const share = () => void shareFiles(files, zipName());
  const download = () => void downloadFiles(files, zipName());
</script>

<Dialog bind:open title={t('lineSheet.title')} description={t('lineSheet.description')}>
  <div class="sheet" bind:this={body} data-testid="line-sheet" data-step={step}>
    {#if step === 'choose'}
      <form id="export-line-sheet" onsubmit={make}>
        <span class="label">{t('lineSheet.format')}</span>
        <SegmentedControl
          label={t('lineSheet.format')}
          items={[
            { value: 'pdf', label: 'PDF' },
            { value: 'png', label: t('lineSheet.png') },
          ]}
          value={format}
          onchange={(value) => (format = value as SheetFormat)}
        />
      </form>
      {#if failure}<p class="failure" role="alert">{failure}</p>{/if}
    {:else if step === 'working'}
      <p class="status" role="status">{progressText}</p>
      {#if progress}
        <progress max={progress.total} value={progress.done} aria-label={progressText}></progress>
      {:else}
        <progress aria-label={progressText}></progress>
      {/if}
    {:else}
      <p class="status" role="status">{t('lineSheet.ready', { count: files.length })}</p>
    {/if}
  </div>
  {#snippet footer()}
    {#if step === 'choose'}
      <Button onclick={() => (open = false)}>{t('common.cancel')}</Button>
      <Button variant="primary" icon={FileText} type="submit" form="export-line-sheet">{t('lineSheet.make')}</Button>
    {:else if step === 'working'}
      <Button onclick={reset} data-main>{t('common.cancel')}</Button>
    {:else}
      <Button variant="ghost" onclick={reset}>{t('mockup.change')}</Button>
      <Button onclick={() => (open = false)}>{t('common.close')}</Button>
      {#if shares}
        <Button icon={Download} onclick={download}>{files.length > 1 ? t('mockup.downloadZip') : t('mockup.download')}</Button>
        <Button variant="primary" icon={Share} onclick={share} data-main>{t('mockup.share')}</Button>
      {:else}
        <Button variant="primary" icon={Download} onclick={download} data-main>
          {files.length > 1 ? t('mockup.downloadZip') : t('mockup.download')}
        </Button>
      {/if}
    {/if}
  {/snippet}
</Dialog>

<style>
  .sheet {
    display: grid;
    gap: var(--space-3);
  }
  form {
    display: grid;
    gap: var(--space-2);
  }
  .label {
    font-weight: 600;
  }
  .status {
    margin: 0;
  }
  progress {
    width: 100%;
  }
  .failure {
    margin: 0;
  }
</style>
