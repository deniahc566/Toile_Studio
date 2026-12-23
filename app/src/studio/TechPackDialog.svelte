<!--
Export tech pack (v2 ticket 13): the flats of the design on screen as a preview, the paper (A4 or
Letter), then "Make PDF". Only a design on its template has a tech pack: for a design that left it
the dialog says so and makes no file. `ExportMenu.svelte` loads this dialog, and with it the PDF
code, when the user asks for it.
-->
<script lang="ts">
  import FileText from '@lucide/svelte/icons/file-text';
  import { Button, Dialog, SegmentedControl, toast } from '@toile/ui';
  import type { EngineStore } from '../engine.svelte.js';
  import { exportPdfFile } from '../export.js';
  import type { FlatView, TechPack } from '../generated/toile_web.js';
  import { errorText, t } from '../i18n/i18n.svelte.js';
  import { makeTechPackPdf } from '../tech-pack/load.js';
  import type { PaperSize } from '../tech-pack/pdf.js';

  interface Props {
    open?: boolean;
    engine: EngineStore;
  }
  let { open = $bindable(false), engine }: Props = $props();

  let paper: PaperSize = $state('a4');
  let working = $state(false);

  const design = $derived(engine.snapshot?.project?.designs.find((d) => d.shown) ?? null);

  /** The tech pack of the design on screen, or why there is none. */
  const made: { pack: TechPack } | { problem: string } | null = $derived.by(() => {
    // The snapshot changes with every command: the pack is of the design as it is now.
    const core = engine.core;
    if (!open || !core?.techPack || !design) return null;
    try {
      return { pack: core.techPack(design.id) };
    } catch (error) {
      return { problem: errorText(error, 'techPack.notMade') };
    }
  });
  const pack = $derived(made && 'pack' in made ? made.pack : null);
  const problem = $derived(made && 'problem' in made ? made.problem : null);

  /** A wide garment (long sleeves) has its two views one over the other, so that they stay large. */
  const stacked = $derived(pack?.views.some(({ bounds: [x0, y0, x1, y1] }) => x1 - x0 > 1.2 * (y1 - y0)) ?? false);

  const viewBox = ({ bounds: [x0, y0, x1, y1] }: FlatView) => `${x0 - 1} ${y0 - 1} ${x1 - x0 + 2} ${y1 - y0 + 2}`;

  async function make(event: Event) {
    event.preventDefault();
    if (!pack || working) return;
    working = true;
    try {
      const bytes = await makeTechPackPdf(pack, paper);
      await exportPdfFile(bytes, `${pack.name} tech pack`);
      open = false;
    } catch (error) {
      console.error(error);
      toast(errorText(error, 'techPack.notMade'), { tone: 'danger' });
    } finally {
      working = false;
    }
  }
</script>

<Dialog bind:open title={t('techPack.title')} description={t('techPack.description')}>
  <div data-testid="tech-pack">
    {#if problem}
      <p class="problem" role="alert">{problem}</p>
    {:else if pack}
      <form id="export-tech-pack" onsubmit={make}>
        <div class={['flats', stacked && 'stacked']} role="img" aria-label={t('techPack.preview', { name: pack.name })}>
          {#each pack.views as view (view.view)}
            <figure>
              <svg viewBox={viewBox(view)} aria-hidden="true">
                {#each view.shapes as shape, i (i)}
                  <path d={shape.d} class={[shape.fill, shape.stroke, shape.dash && 'dash']} />
                {/each}
              </svg>
              <figcaption>{t(view.view === 'front' ? 'techPack.front' : 'techPack.back')}</figcaption>
            </figure>
          {/each}
        </div>
        <div class="field">
          <span class="label">{t('patternExport.paper')}</span>
          <SegmentedControl
            label={t('patternExport.paper')}
            items={[
              { value: 'a4', label: 'A4' },
              { value: 'letter', label: 'Letter' },
            ]}
            value={paper}
            onchange={(value) => (paper = value as PaperSize)}
          />
        </div>
      </form>
    {/if}
  </div>
  {#snippet footer()}
    <Button onclick={() => (open = false)}>{t('common.cancel')}</Button>
    <Button variant="primary" icon={FileText} type="submit" form="export-tech-pack" disabled={!pack || working}>
      {working ? t('patternExport.working') : t('patternExport.make')}
    </Button>
  {/snippet}
</Dialog>

<style>
  form {
    display: grid;
    gap: var(--space-4);
  }
  .flats {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--space-3);
  }
  .flats.stacked {
    grid-template-columns: 1fr;
  }
  .stacked svg {
    max-height: 170px;
  }
  figure {
    margin: 0;
    display: grid;
    gap: var(--space-2);
    text-align: center;
  }
  svg {
    width: 100%;
    height: auto;
    max-height: 260px;
    fill: none;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  path {
    vector-effect: non-scaling-stroke;
  }
  path.paper {
    fill: var(--surface-raised);
  }
  path.inside {
    fill: var(--surface-control-hover);
  }
  path.outline {
    stroke: var(--ink);
    stroke-width: 1.6;
  }
  path.detail {
    stroke: var(--ink);
    stroke-width: 0.8;
  }
  path.dash {
    stroke-dasharray: 3 2;
  }
  figcaption {
    color: var(--ink-muted);
  }
  .field {
    display: grid;
    gap: var(--space-2);
  }
  .label {
    font-weight: 600;
  }
  .problem {
    margin: 0;
  }
</style>
