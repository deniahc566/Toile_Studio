<!--
Export pattern (v2 ticket 09): the paper (A4 or Letter pages, or one A0 sheet) and the sizes (this
size, or all the sizes of the size chart with a line style each), then "Make PDF". The engine drafts
the pieces; the PDF code loads here, not before (`pattern-export.ts`).
-->
<script lang="ts">
  import FileText from '@lucide/svelte/icons/file-text';
  import { Button, Dialog, SegmentedControl, toast } from '@toile/ui';
  import type { EngineStore } from '../engine.svelte.js';
  import { sizeCharts } from '../generated/toile_web.js';
  import { errorText, t } from '../i18n/i18n.svelte.js';
  import { EmptyPattern, exportPattern, exportSizes, gradingSizes, type PaperId } from '../pattern-export.js';

  interface Props {
    open?: boolean;
    engine: EngineStore;
  }
  let { open = $bindable(false), engine }: Props = $props();

  let paper: PaperId = $state('a4');
  let sizes: 'now' | 'all' = $state('now');
  let working = $state(false);

  const project = $derived(engine.snapshot?.project ?? null);
  const own = $derived(open && engine.status === 'ready' ? exportSizes(project, sizeCharts()) : []);
  const grading = $derived(own.length > 1);
  /** The sizes of the "All sizes" choice, also while it is off. */
  const names = $derived(grading || !open || engine.status !== 'ready' ? own : gradingSizes(sizeCharts()));
  // A project that cannot grade makes this size, even if "all" was chosen before.
  const chosen: 'now' | 'all' = $derived(grading ? sizes : 'now');

  async function make(event?: Event) {
    event?.preventDefault();
    const core = engine.core;
    if (!core || !project || working) return;
    working = true;
    try {
      await exportPattern(core, { paper, allSizes: chosen === 'all' }, names, project.name);
      open = false;
    } catch (error) {
      toast(error instanceof EmptyPattern ? t('patternExport.noPieces') : errorText(error, 'patternExport.failed'), { tone: 'danger' });
    } finally {
      working = false;
    }
  }
</script>

<Dialog bind:open title={t('patternExport.title')} description={t('patternExport.description')}>
  <form id="export-pattern" onsubmit={make}>
    <div class="field">
      <span class="label">{t('patternExport.paper')}</span>
      <SegmentedControl
        label={t('patternExport.paper')}
        items={[
          { value: 'a4', label: t('patternExport.paperA4') },
          { value: 'letter', label: t('patternExport.paperLetter') },
          { value: 'a0', label: t('patternExport.paperA0') },
        ]}
        value={paper}
        onchange={(value) => (paper = value as PaperId)}
      />
    </div>
    <div class="field">
      <span class="label">{t('patternExport.sizes')}</span>
      <SegmentedControl
        label={t('patternExport.sizes')}
        items={[
          { value: 'now', label: t('patternExport.sizeNow') },
          { value: 'all', label: t('patternExport.sizeAll', { sizes: names.join(' · ') }), disabled: !grading },
        ]}
        value={chosen}
        onchange={(value) => (sizes = value as 'now' | 'all')}
      />
      <p class="help">{grading ? t('patternExport.sizeAllHelp') : t('patternExport.sizeAllOff')}</p>
    </div>
  </form>
  {#snippet footer()}
    <Button onclick={() => (open = false)}>{t('common.cancel')}</Button>
    <Button variant="primary" icon={FileText} type="submit" form="export-pattern" disabled={working}>
      {working ? t('patternExport.working') : t('patternExport.make')}
    </Button>
  {/snippet}
</Dialog>

<style>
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
  .help {
    margin: 0;
    color: var(--text-muted);
  }
</style>
