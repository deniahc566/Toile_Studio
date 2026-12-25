<!--
Export mockup images and Export 360° video (v2 ticket 10), one dialog with three steps: the options,
the work (it waits until the cloth is at rest, then draws; Cancel stops it) and the result, with a
picture of each file and the buttons that save them. The share sheet of an iPad needs a tap after
the work, so the files are not saved by themselves. This code loads when a menu item asks for it
(ExportMenu.svelte), not with the app.
-->
<script lang="ts">
  import Download from '@lucide/svelte/icons/download';
  import Images from '@lucide/svelte/icons/images';
  import Share from '@lucide/svelte/icons/share';
  import Video from '@lucide/svelte/icons/video';
  import { Button, Dialog, SegmentedControl, Toggle } from '@toile/ui';
  import { onDestroy, tick, untrack } from 'svelte';
  import type { EngineStore } from '../engine.svelte.js';
  import type { Engine } from '../generated/toile_web.js';
  import { errorText, t } from '../i18n/i18n.svelte.js';
  import type { Simulation } from '../viewport/simulation.svelte.js';
  import type { ViewportView } from '../viewport/viewport-view.svelte.js';
  import { makeImages, type MockupImage, type Progress } from './images.js';
  import { FINAL_SAMPLES, FINAL_VIDEO_SAMPLES, LIGHTS, colorBytes, mockupFileName, type Background, type LightSetup, type MockupView } from './plan.js';
  import { MockupError, keepScreenOn, type MockupHost } from './render.js';
  import { canShare, downloadFiles, shareFiles } from './save.js';
  import { makeVideo } from './video/turntable.js';

  interface Props {
    open?: boolean;
    kind: 'images' | 'video';
    engine: EngineStore;
    viewport: Pick<ViewportView, 'status' | 'wasm' | 'imagesReady' | 'personSettled'>;
    simulation: Simulation;
    /** The project's name (the files' name). */
    name: string;
  }
  let { open = $bindable(false), kind, engine, viewport, simulation, name }: Props = $props();

  let avatar = $state<'avatar' | 'ghost'>('avatar');
  let background = $state<Background>('white');
  let imageSize = $state<'2048' | '1024'>('2048');
  let videoSize = $state<'1080' | '720'>('1080');
  let colorwayChoice = $state<'all' | 'one'>('all');
  // Images are final (v2 ticket 32) unless the user asks for quick ones; a video, which is 180 pictures, the other way.
  let imageQuality = $state<'final' | 'quick'>('final');
  let videoQuality = $state<'final' | 'quick'>('quick');
  const LIGHT_NAMES = { softbox: 'mockup.light.softbox', window: 'mockup.light.window', dramatic: 'mockup.light.dramatic' } as const;
  let light = $state<LightSetup>('softbox');
  let fineCloth = $state(true);
  // Not with a stretch knit (v2 ticket 37): a tight garment with a finer mesh does not come to rest, and it bunches.
  // Only the fabrics of the pieces in the pictures: the shown design's, or all without one.
  const stretchKnit = $derived.by(() => {
    const project = engine.snapshot?.project;
    if (!project) return false;
    const shown = project.designs.find((d) => d.shown);
    const worn = new Set(project.pieces.filter((p) => !shown || shown.pieces.includes(p.id)).map((p) => p.fabric));
    return project.fabrics.some((f) => worn.has(f.id) && (f.properties.stretchLimit ?? 0) > 0);
  });
  // The canvas is not reactive: its status is, and says when there is one.
  const supported = $derived.by(() => {
    void viewport.status;
    return open && (viewport.wasm?.studioSupported ?? false);
  });
  const quality = $derived(!supported ? 'quick' : kind === 'images' ? imageQuality : videoQuality);

  // The shaded background is one of a final picture.
  const shown = $derived<Background>(
    (kind === 'video' && background === 'transparent') || (quality === 'quick' && background === 'shaded') ? 'white' : background,
  );

  let step = $state<'choose' | 'working' | 'done'>('choose');
  /** The finer cloth could not be made for these pictures. */
  let coarse = $state(false);
  let progress = $state<Exclude<Progress, { phase: 'coarse' }>>({ phase: 'waiting' });
  let failure = $state<string | null>(null);
  let images = $state.raw<MockupImage[]>([]);
  let video = $state.raw<File | null>(null);
  /** The object URL of each result, in their order. */
  let urls = $state.raw<string[]>([]);
  let controller: AbortController | null = null;
  /** The frames of the video show on it while they are made. */
  let preview: HTMLCanvasElement | undefined = $state();
  /** Its background is the theme's color. */
  let probe: HTMLElement | undefined = $state();
  let body: HTMLElement | undefined = $state();

  const colorways = $derived(engine.snapshot?.project?.colorways ?? []);
  const activeColorway = $derived(colorways.find((colorway) => colorway.active) ?? null);
  const files = $derived(kind === 'images' ? images.map((image) => image.file) : video ? [video] : []);
  const shares = $derived(step === 'done' && files.length > 0 && canShare(files));
  const viewNames = $derived<Record<MockupView, string>>({ front: t('mockup.front'), back: t('mockup.backView'), side: t('mockup.side') });
  const progressText = $derived(
    progress.phase === 'waiting'
      ? t('mockup.waiting')
      : progress.phase === 'fine'
        ? t('mockup.refining')
      : t(kind === 'images' ? 'mockup.progress' : 'video.progress', { done: Math.min(progress.total, progress.done + 1), total: progress.total }),
  );
  const timeText = $derived.by(() => {
    if (progress.phase !== 'working' || progress.secondsLeft === undefined) return '';
    const seconds = progress.secondsLeft;
    return seconds < 90 ? t('mockup.secondsLeft', { count: Math.max(5, Math.round(seconds / 5) * 5) }) : t('mockup.minutesLeft', { count: Math.round(seconds / 60) });
  });

  const host: MockupHost = {
    canvas: () => viewport.wasm,
    // The wasm engine (the canvas reads its pieces), as the simulation gets it.
    engine: () => (engine.status === 'ready' && engine.core && 'meshJobs' in engine.core ? (engine.core as unknown as Engine) : null),
    // With the person too, when the view shows one (v2 ticket 22): the images show what the view shows.
    imagesReady: () => viewport.imagesReady && viewport.personSettled,
    get simulation() {
      return simulation;
    },
  };

  function clear() {
    for (const url of urls) URL.revokeObjectURL(url);
    urls = [];
    images = [];
    video = null;
  }

  function reset() {
    controller?.abort();
    controller = null;
    clear();
    failure = null;
    step = 'choose';
  }

  // Closed (Cancel, Escape, a click outside), or the other export: the work stops.
  $effect(() => {
    void kind;
    const visible = open;
    untrack(() => {
      if (!visible || step !== 'working') reset();
    });
  });
  onDestroy(() => {
    controller?.abort();
    clear();
  });

  function colorOf(choice: Background): [number, number, number] | null {
    if (choice === 'transparent') return null;
    if (choice === 'white' || choice === 'shaded' || !probe) return [255, 255, 255];
    return colorBytes(getComputedStyle(probe).backgroundColor);
  }

  async function focusFooter() {
    await tick();
    body?.closest('[role="dialog"]')?.querySelector<HTMLElement>('[data-main]')?.focus();
  }

  async function make(event?: Event) {
    event?.preventDefault();
    if (step === 'working') return;
    clear();
    failure = null;
    const run = new AbortController();
    controller = run;
    const color = colorOf(shown);
    const look =
      quality === 'final'
        ? {
            light: LIGHTS.indexOf(light),
            // The browser test takes fewer: in software each sample costs seconds.
            samples: (globalThis as { __toileFinalSamples?: number }).__toileFinalSamples ?? (kind === 'images' ? FINAL_SAMPLES : FINAL_VIDEO_SAMPLES),
            fine: fineCloth && !stretchKnit,
            gradient: shown === 'shaded',
          }
        : null;
    coarse = false;
    const awake = keepScreenOn();
    step = 'working';
    progress = { phase: 'waiting' };
    await focusFooter();
    const onprogress = (next: Progress) => {
      if (controller !== run) return;
      if (next.phase === 'coarse') coarse = true;
      else progress = next;
    };
    try {
      if (kind === 'images') {
        const made = await makeImages(
          host,
          {
            project: name,
            colorways,
            choice: { avatar: avatar === 'avatar', background: color, size: Number(imageSize), allColorways: colorwayChoice === 'all', final: look },
            viewNames,
          },
          run.signal,
          onprogress,
        );
        run.signal.throwIfAborted();
        images = made;
        urls = made.map((image) => URL.createObjectURL(image.file));
      } else {
        if (!preview) throw new MockupError('mockup.failed');
        const choice = { avatar: avatar === 'avatar', background: color ?? ([255, 255, 255] as [number, number, number]), size: Number(videoSize), final: look };
        const made = await makeVideo(host, choice, name, preview, run.signal, onprogress);
        run.signal.throwIfAborted();
        video = made;
        urls = [URL.createObjectURL(made)];
      }
      step = 'done';
      await focusFooter();
    } catch (error) {
      if (run.signal.aborted) return;
      if (!(error instanceof MockupError)) console.error(error);
      failure = error instanceof MockupError ? t(error.key) : errorText(error, kind === 'images' ? 'mockup.failed' : 'video.failed');
      step = 'choose';
    } finally {
      awake();
      if (controller === run) controller = null;
    }
  }

  const zipName = () => mockupFileName(name, ['mockups'], 'zip');
  // Called in the click: the share sheet needs it.
  const share = () => void shareFiles(files, zipName());
  const download = () => void downloadFiles(files, zipName());
</script>

<Dialog
  bind:open
  title={kind === 'images' ? t('mockup.title') : t('video.title')}
  description={kind === 'images' ? t('mockup.description') : t('video.description')}
  class="mockup-dialog"
>
  <div class="mockup" bind:this={body} data-testid="mockup" data-step={step}>
    <span class="probe" bind:this={probe} aria-hidden="true"></span>
    {#if step === 'choose'}
      <form id="export-mockup" onsubmit={make}>
        <div class="field">
          <span class="label">{t('mockup.avatar')}</span>
          <SegmentedControl
            label={t('mockup.avatar')}
            items={[
              { value: 'avatar', label: t('mockup.onAvatar') },
              { value: 'ghost', label: t('mockup.ghost') },
            ]}
            value={avatar}
            onchange={(value) => (avatar = value as 'avatar' | 'ghost')}
          />
        </div>
        <div class="field">
          <span class="label">{t('mockup.background')}</span>
          <SegmentedControl
            label={t('mockup.background')}
            items={[
              { value: 'white', label: t('mockup.white') },
              ...(quality === 'final' ? [{ value: 'shaded', label: t('mockup.shaded') }] : []),
              { value: 'theme', label: t('mockup.theme') },
              ...(kind === 'images' ? [{ value: 'transparent', label: t('mockup.transparent') }] : []),
            ]}
            value={shown}
            onchange={(value) => (background = value as Background)}
          />
        </div>
        <div class="field">
          <span class="label">{t('mockup.size')}</span>
          {#if kind === 'images'}
            <SegmentedControl
              label={t('mockup.size')}
              items={[
                { value: '2048', label: '2048 px' },
                { value: '1024', label: '1024 px' },
              ]}
              value={imageSize}
              onchange={(value) => (imageSize = value as '2048' | '1024')}
            />
          {:else}
            <SegmentedControl
              label={t('mockup.size')}
              items={[
                { value: '1080', label: '1080 px' },
                { value: '720', label: '720 px' },
              ]}
              value={videoSize}
              onchange={(value) => (videoSize = value as '1080' | '720')}
            />
          {/if}
        </div>
        {#if kind === 'images' && colorways.length > 1}
          <div class="field">
            <span class="label">{t('colorway.title')}</span>
            <SegmentedControl
              label={t('colorway.title')}
              items={[
                { value: 'all', label: t('mockup.allColorways', { count: colorways.length }) },
                { value: 'one', label: t('mockup.oneColorway', { name: activeColorway?.name ?? '' }) },
              ]}
              value={colorwayChoice}
              onchange={(value) => (colorwayChoice = value as 'all' | 'one')}
            />
          </div>
        {/if}
        {#if supported}
          <div class="field">
            <span class="label">{t('mockup.quality')}</span>
            <SegmentedControl
              label={t('mockup.quality')}
              items={[
                { value: 'final', label: t('mockup.final') },
                { value: 'quick', label: t('mockup.quick') },
              ]}
              value={quality}
              onchange={(value) => (kind === 'images' ? (imageQuality = value as 'final' | 'quick') : (videoQuality = value as 'final' | 'quick'))}
            />
          </div>
          {#if quality === 'final'}
            {#if stretchKnit}
              <p class="status">{t('mockup.noFineCloth')}</p>
            {:else}
              <Toggle label={t('mockup.fineCloth')} bind:checked={fineCloth} />
            {/if}
            <div class="field">
              <span class="label">{t('mockup.light')}</span>
              <SegmentedControl
                label={t('mockup.light')}
                items={LIGHTS.map((value) => ({ value, label: t(LIGHT_NAMES[value]) }))}
                value={light}
                onchange={(value) => (light = value as LightSetup)}
              />
              <p class="hint">{kind === 'images' ? t('mockup.finalHint') : t('video.finalHint')}</p>
            </div>
          {/if}
        {:else}
          <p class="hint">{t('mockup.noFinal')}</p>
        {/if}
        {#if failure}<p class="failure" role="alert">{failure}</p>{/if}
      </form>
    {:else}
      {#if step === 'working'}
        <p class="status" role={progress.phase === 'waiting' ? 'status' : undefined}>{progressText}</p>
        {#if progress.phase === 'fine'}
          <progress max={1} value={progress.part} aria-label={progressText}></progress>
        {:else if progress.phase === 'working'}
          <progress max={progress.total} value={progress.done + (progress.part ?? 0)} aria-label={progressText}></progress>
        {:else}
          <progress aria-label={progressText}></progress>
        {/if}
        {#if timeText}<p class="hint">{timeText}</p>{/if}
        <p class="hint">{t('mockup.keepOpen')}</p>
        {#if coarse}<p class="hint">{t('mockup.coarse')}</p>{/if}
      {:else}
        <p class="status" role="status">
          {kind === 'images' ? t('mockup.ready', { count: images.length }) : t('video.ready', { format: video?.type === 'video/mp4' ? 'MP4' : 'WebM' })}
        </p>
        {#if coarse}<p class="hint">{t('mockup.coarse')}</p>{/if}
        {#if kind === 'images'}
          <ul class="images">
            {#each images as image, i (image.file.name + i)}
              {@const caption = image.colorway ? `${viewNames[image.view]} · ${image.colorway}` : viewNames[image.view]}
              <li>
                <figure>
                  <img src={urls[i]} alt={caption} />
                  <figcaption>{caption}</figcaption>
                </figure>
              </li>
            {/each}
          </ul>
        {:else if video}
          <!-- A silent turn around the garment: no captions. -->
          <!-- svelte-ignore a11y_media_has_caption -->
          <video class="turn" src={urls[0]} aria-label={t('video.preview')} controls loop muted autoplay playsinline></video>
        {/if}
      {/if}
    {/if}
    {#if kind === 'video'}
      <canvas class="turn" bind:this={preview} hidden={step !== 'working' || progress.phase !== 'working' || progress.done === 0} aria-hidden="true"></canvas>
    {/if}
  </div>
  {#snippet footer()}
    {#if step === 'choose'}
      <Button onclick={() => (open = false)}>{t('common.cancel')}</Button>
      <Button variant="primary" icon={kind === 'images' ? Images : Video} type="submit" form="export-mockup">
        {kind === 'images' ? t('mockup.make') : t('video.make')}
      </Button>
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
  :global(.tl-dialog.mockup-dialog) {
    width: 560px;
    max-height: calc(100dvh - 32px);
    overflow: auto;
  }
  :global(.mockup-dialog .tl-dialog__foot) {
    flex-wrap: wrap;
  }
  .mockup {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--space-4);
  }
  form {
    display: grid;
    gap: var(--space-4);
  }
  .field {
    display: grid;
    gap: var(--space-2);
  }
  .label {
    font-weight: 600;
  }
  .probe {
    display: none;
    background: var(--surface-app);
  }
  .status,
  .failure,
  .hint {
    margin: 0;
  }
  .hint {
    font-size: var(--tl-label);
    color: var(--ink-muted);
  }
  .failure {
    color: var(--status-danger);
  }
  progress {
    width: 100%;
    accent-color: var(--accent-fill);
  }
  .images {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--space-2);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  figure {
    display: grid;
    gap: var(--space-1);
    margin: 0;
  }
  /* The squares show what is transparent. */
  img {
    width: 100%;
    height: auto;
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
    background: repeating-conic-gradient(var(--surface-control-hover) 0% 25%, var(--surface-raised) 0% 50%) 0 0 / 16px 16px;
  }
  figcaption {
    overflow-wrap: anywhere;
    font-size: var(--tl-label);
    color: var(--ink-muted);
  }
  .turn {
    justify-self: center;
    width: min(100%, 360px);
    aspect-ratio: 1;
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
  }
  .turn[hidden] {
    display: none;
  }
</style>
