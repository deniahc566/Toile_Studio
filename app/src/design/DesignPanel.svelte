<!--
The Design panel in the inspector (v2 ticket 01): the size and the options of the design made from
a template (File › New from template). Each change is one command (setDesignSize or
setDesignOption) and one undo step: the engine makes the design's pieces again. The 3D view
follows after Simulate.

It shows, as the Avatar section, when no piece is selected. A design whose pieces were edited is
detached: the panel says so and has no fields. Ticket v2 03 moves it into the new editor.
-->
<script lang="ts">
  import { Button, InspectorSection, NumberField, Prop, SegmentedControl, Select } from '@toile/ui';
  import type { Editor } from '../editor.svelte.js';
  import type { EngineStore } from '../engine.svelte.js';
  import { sizeCharts, type DesignOption, type DesignSnapshot } from '../generated/toile_web.js';
  import { t, type MessageKey } from '../i18n/i18n.svelte.js';
  import { attachName, chartSize, detailName, detailOptions, setDetail, setDetailOption, setLining, maxLining, NEW_LINING, setOption, shownDesign, softForPleats, templateName, templateText } from './design.js';

  let { editor, engine }: { editor: Editor; engine: EngineStore } = $props();

  const shown = $derived(editor.canEdit && editor.selectedPieces.length === 0);
  const design = $derived(shownDesign(engine.snapshot?.project?.designs ?? []));
  const size = $derived(chartSize(design?.size ?? null));
  const chart = $derived.by(() => {
    const current = design?.size;
    return current?.type === 'chart' ? (sizeCharts().find((c) => c.id === current.chart) ?? null) : null;
  });

  function setSize(target: DesignSnapshot, next: string) {
    const current = target.size;
    if (current?.type !== 'chart' || current.size === next) return;
    engine.dispatch({ type: 'setDesignSize', design: target.id, size: { ...current, size: next } });
  }

  function setChoice(target: DesignSnapshot, option: DesignOption, value: string) {
    if (option.value === value) return;
    engine.dispatch(setOption(target, option.name, value));
  }

  function setNumber(target: DesignSnapshot, option: DesignOption, value: number) {
    if (option.value === value) return;
    engine.dispatch(setOption(target, option.name, value));
  }

  /** Puts the detail on its attach point; '' takes it off (v2 ticket 05). */
  function chooseDetail(target: DesignSnapshot, kind: string, id: string) {
    const current = target.attach.find((a) => a.kind === kind)?.detail ?? '';
    if (id !== current) engine.dispatch(setDetail(target, kind, id === '' ? null : id));
  }

  function lining(target: DesignSnapshot, shorter: number | null) {
    engine.dispatch(setLining(target, shorter));
  }

  function setDetailNumber(target: DesignSnapshot, kind: string, option: DesignOption, value: number) {
    if (option.value === value) return;
    engine.dispatch(setDetailOption(target, kind, option.name, value));
  }
</script>

{#if shown && design && design.template}
  <InspectorSection title={t('design.title')}>
    <p class="name" data-testid="design-template">{templateName(design.template)}</p>
    {#if !design.live}
      <p class="note">{t('design.detached')}</p>
    {:else}
      {#if chart && size}
        <Prop label={t('design.size')}>
          <SegmentedControl
            label={t('design.size')}
            items={chart.sizes.map((s) => ({ value: s, label: s }))}
            value={size}
            onchange={(next) => setSize(design, next)}
          />
        </Prop>
      {/if}
      {#each design.options as option (option.name)}
        {@const label = templateText(`designOption.${option.name}`)}
        <Prop {label}>
          {#if option.kind === 'choice'}
            <SegmentedControl
              {label}
              items={option.choices.map((c) => ({ value: c, label: templateText(`designChoice.${option.name}.${c}`) }))}
              value={option.value}
              onchange={(next) => setChoice(design, option, next)}
            />
          {:else}
            <NumberField
              aria-label={label}
              unit={option.unit}
              min={option.min}
              max={option.max}
              step={option.step}
              precision={1}
              value={option.value}
              onchange={(value) => setNumber(design, option, value)}
            />
          {/if}
        </Prop>
      {/each}
      {#each design.attach.filter((a) => a.offered.length > 0) as group (group.kind)}
        <Prop label={attachName(group.kind)}>
          <Select
            label={attachName(group.kind)}
            items={[{ value: '', label: t('details.none') }, ...group.offered.map((id) => ({ value: id, label: detailName(id) }))]}
            value={group.detail ?? ''}
            onchange={(next) => chooseDetail(design, group.kind, next)}
          />
        </Prop>
        {#if softForPleats(group, design, engine.snapshot!.project!)}
          <p class="note">{t('details.softForPleats')}</p>
        {/if}
      {/each}
      {#each detailOptions(design) as { attach, option } (`${attach}:${option.name}`)}
        {@const label = templateText(`designOption.${option.name}`)}
        {#if option.kind === 'number'}
          <Prop {label}>
            <NumberField
              aria-label={label}
              unit={option.unit}
              min={option.min}
              max={option.max}
              step={option.step}
              precision={1}
              value={option.value}
              onchange={(value) => setDetailNumber(design, attach, option, value)}
            />
          </Prop>
        {/if}
      {/each}
      {#if design.noLining}
        <p class="note">{t(design.noLining as MessageKey)}</p>
      {/if}
      {#if design.lining}
        {#if design.lining.shorter === undefined || design.lining.shorter === null}
          <p class="note">{t('design.liningSlow')}</p>
          <div class="tl-section__actions">
            <Button onclick={() => lining(design, NEW_LINING)}>{t('undo.addLining')}</Button>
          </div>
        {:else}
          <Prop label={t('design.liningShorter')}>
            <NumberField
              aria-label={t('design.liningShorter')}
              unit="cm"
              min={0}
              max={maxLining()}
              step={0.5}
              precision={1}
              value={design.lining.shorter / 10}
              onchange={(value) => lining(design, value * 10)}
            />
          </Prop>
          <div class="tl-section__actions">
            <Button variant="quiet-danger" onclick={() => lining(design, null)}>{t('undo.removeLining')}</Button>
          </div>
        {/if}
      {/if}
      <!-- Underneath in an outfit, the mannequin is the outer design's (v2 ticket 34). -->
      <p class="note">{t(engine.snapshot?.project?.outfit[0] === design.id ? 'design.noteUnder' : 'design.note')}</p>
    {/if}
  </InspectorSection>
{/if}

<style>
  .name {
    margin: 0;
    font-weight: 600;
  }

  .note {
    margin: 0;
    padding-top: var(--space-1);
    color: var(--ink-muted);
  }
</style>
