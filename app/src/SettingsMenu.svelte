<!--
The Settings button at the right of the header (ticket 62) and its panel: Theme, Language, Density
and whether the browser keeps the projects on this device (StorageNote, with Export project). The
choices are kept on this device (DeviceSettings, and the language's own key). If the browser
refused persistent storage, the button has a warning mark once on this device, until the panel
opens (StoragePersistence.attention): the warning is not a message over the canvases.
-->
<script lang="ts">
  import SettingsIcon from '@lucide/svelte/icons/settings';
  import { IconButton, Popover, SegmentedControl, type DensitySetting, type Locale, type Theme } from '@toile/ui';
  import { locale, setLocale, t } from './i18n/i18n.svelte.js';
  import StorageNote from './pwa/StorageNote.svelte';
  import type { StoragePersistence } from './pwa/persistence.svelte.js';
  import type { DeviceSettings } from './settings.svelte.js';

  interface Props {
    settings: DeviceSettings;
    /** The storage state. Null if this browser cannot keep projects (tests). */
    persistence?: StoragePersistence | null;
    /** Exports the open project. Null if no project is open. */
    onExport?: (() => void) | null;
  }
  let { settings, persistence = null, onExport = null }: Props = $props();

  let open = $state(false);
  const uid = $props.id();
  const attention = $derived(persistence?.attention ?? false);

  $effect(() => {
    if (open) persistence?.seen();
  });
</script>

<Popover bind:open label={t('settings.title')} align="end">
  {#snippet trigger(props)}
    <span class="trigger">
      <IconButton
        {...props}
        icon={SettingsIcon}
        label={t('settings.title')}
        aria-describedby={attention ? `${uid}-attention` : undefined}
        data-attention={attention ? '' : undefined}
      />
      {#if attention}
        <span class="mark" aria-hidden="true"></span>
        <span class="tl-sr-only" id="{uid}-attention">{persistence?.message?.text}</span>
      {/if}
    </span>
  {/snippet}
  <div class="settings">
    <div class="row">
      <span class="tl-label">{t('settings.theme')}</span>
      <SegmentedControl
        label={t('settings.theme')}
        bind:value={() => settings.theme, (v) => settings.setTheme(v as Theme)}
        items={[
          { value: 'light', label: t('settings.light') },
          { value: 'dark', label: t('settings.dark') },
        ]}
      />
    </div>
    <div class="row">
      <span class="tl-label">{t('settings.language')}</span>
      <SegmentedControl
        label={t('settings.language')}
        bind:value={() => locale(), (v) => setLocale(v as Locale)}
        items={[
          { value: 'en', label: t('language.en') },
          { value: 'vi', label: t('language.vi') },
        ]}
      />
    </div>
    <div class="row">
      <span class="tl-label">{t('settings.density')}</span>
      <SegmentedControl
        label={t('settings.density')}
        bind:value={() => settings.density, (v) => settings.setDensity(v as DensitySetting)}
        items={[
          { value: 'auto', label: t('settings.densityAuto') },
          { value: 'compact', label: t('settings.densityCompact') },
          { value: 'touch', label: t('settings.densityTouch') },
        ]}
      />
    </div>
    {#if persistence}
      <StorageNote {persistence} {onExport} />
    {/if}
  </div>
</Popover>

<style>
  .trigger {
    position: relative;
    display: inline-flex;
  }
  /* The warning mark: a status-warning dot at the top right of the icon (a shape and a color; the
     description gives the words). */
  .mark {
    position: absolute;
    top: 6px;
    right: 6px;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--status-warning);
    box-shadow: 0 0 0 2px var(--surface-panel);
    pointer-events: none;
  }
  .settings {
    display: grid;
    gap: var(--space-3);
  }
  .row {
    display: grid;
    gap: var(--space-1);
  }
  .settings :global(.tl-seg) {
    justify-self: start;
  }
  .settings > :global(*) {
    margin: 0;
  }
</style>
