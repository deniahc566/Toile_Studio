// @toile/ui — Toile interface components for Svelte 5.
// Import the styles once at the root of the app:  import '@toile/ui/toile.css';

export { default as ToileProvider } from './components/ToileProvider.svelte';

// actions
export { default as Button } from './components/Button.svelte';
export { default as IconButton } from './components/IconButton.svelte';
export { default as SegmentedControl } from './components/SegmentedControl.svelte';
export { default as Toggle } from './components/Toggle.svelte';

// inputs
export { default as NumberField } from './components/NumberField.svelte';
export { default as TextField } from './components/TextField.svelte';
export { default as Select } from './components/Select.svelte';
export { default as Slider } from './components/Slider.svelte';
export { default as ColorSwatch } from './components/ColorSwatch.svelte';

// navigation
export { default as Tabs } from './components/Tabs.svelte';
export { default as ToolRail, type Tool } from './components/ToolRail.svelte';
export { default as Menu } from './components/Menu.svelte';
export { default as MenuItem } from './components/MenuItem.svelte';
export { default as MenuSub } from './components/MenuSub.svelte';
export { default as MenuGroup } from './components/MenuGroup.svelte';
export { default as MenuSeparator } from './components/MenuSeparator.svelte';
export { default as ContextMenu } from './components/ContextMenu.svelte';
export { default as TreeList, type TreeNode } from './components/TreeList.svelte';

// containers
export { default as Inspector } from './components/Inspector.svelte';
export { default as InspectorSection } from './components/InspectorSection.svelte';
export { default as Prop } from './components/Prop.svelte';
export { default as Tooltip } from './components/Tooltip.svelte';
export { default as Popover } from './components/Popover.svelte';
export { default as Dialog } from './components/Dialog.svelte';
export { default as ConfirmDialog } from './components/ConfirmDialog.svelte';

// feedback
export { default as Toaster } from './components/Toaster.svelte';
export { default as Badge } from './components/Badge.svelte';
export { default as StatusBar } from './components/StatusBar.svelte';
export { default as MapLegend } from './components/MapLegend.svelte';

// brand surfaces (engraving: splash, empty states, the Salon backdrop)
export { default as Motif } from './components/Motif.svelte';
export { default as Rule } from './components/Rule.svelte';
export { default as ToileBackground } from './components/ToileBackground.svelte';
export { default as EmptyState } from './components/EmptyState.svelte';
export { default as Splash } from './components/Splash.svelte';
export { motifNames, motifSvg, type MotifName } from './motifs/motifs.js';
export { prepareMotif, motifParts } from './motifs/prepare.js';

// icons
export { default as ToolIcon } from './icons/ToolIcon.svelte';
export * from './icons/index.js';
export { toolIconNodes, toolIconNames, type ToolIconName, type IconNode } from './icons/tool-icons.js';

// helpers
export { toast, toasts, ToastQueue, MAX_TOASTS } from './toast.svelte.js';
export type { ToastItem, ToastOptions, ToastTone, ToastAction } from './toast.svelte.js';
export { longPress } from './long-press.js';
export { isShortcutBlocked, isTextField, type ShortcutKey } from './shortcuts.js';
export { evaluate, format, clamp, roundTo, decimalsOf } from './numeric.js';
export { getToileSettings, getLocale, type ToileSettings, type Theme, type Density, type DensitySetting } from './context.js';
export {
  LOCALES,
  browserLocale,
  isLocale,
  formatCount,
  formatNumber,
  formatPlain,
  THOUSANDS,
  interpolate,
  uiCatalogs,
  uiText,
  type Locale,
  type MessageValue,
  type MessageValues,
  type UiTextKey,
} from './i18n.js';
export type { IconComponent, TriggerProps } from './types.js';
