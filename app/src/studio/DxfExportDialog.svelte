<!--
Export pattern (DXF) (v2 ticket 31): the standard (DXF-AAMA or ASTM D6673) and the sizes (this
size, or all the sizes of the size chart), then "Make DXF". This dialog and the DXF code load when
the user asks for it.
-->
<script lang="ts">
  import DraftingCompass from '@lucide/svelte/icons/drafting-compass';
  import { Button, Dialog, SegmentedControl, toast } from '@toile/ui';
  import type { EngineStore } from '../engine.svelte.js';
  import { sizeCharts } from '../generated/toile_web.js';
  import { errorText, t } from '../i18n/i18n.svelte.js';
  import { EmptyPattern, exportSizes, gradingSizes } from '../pattern-export.js';
  import { exportPatternDxf } from '../pattern-dxf/export.js';
  import type { DxfFlavor } from '../pattern-dxf/make.js';

  interface Props {
    open?: boolean;
    engine: EngineStore;
  }
  let { open = $bindable(false), engine }: Props = $props();

  let flavor: DxfFlavor = $state('aama');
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
      await exportPatternDxf(core, project, { flavor, allSizes: chosen === 'all' }, names);
      open = false;
    } catch (error) {
      toast(error instanceof EmptyPattern ? t('patternExport.noPieces') : errorText(error, 'dxfExport.failed'), { tone: 'danger' });
    } finally {
      working = false;
    }
  }
</script>

<Dialog bind:open title={t('dxfExport.title')} description={t('dxfExport.description')}>
  <form id="export-dxf" onsubmit={make}>
    <div class="field">
      <span class="label">{t('dxfExport.standard')}</span>
      <SegmentedControl
        label={t('dxfExport.standard')}
        items={[
          { value: 'aama', label: 'AAMA' },
          { value: 'astm', label: 'ASTM D6673' },
        ]}
        value={flavor}
        onchange={(value) => (flavor = value as DxfFlavor)}
      />
      <p class="help">{t('dxfExport.standardHelp')}</p>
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
      <p class="help">{grading ? t('dxfExport.sizeAllHelp') : t('patternExport.sizeAllOff')}</p>
    </div>
  </form>
  {#snippet footer()}
    <Button onclick={() => (open = false)}>{t('common.cancel')}</Button>
    <Button variant="primary" icon={DraftingCompass} type="submit" form="export-dxf" disabled={working}>
      {t('dxfExport.make')}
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
