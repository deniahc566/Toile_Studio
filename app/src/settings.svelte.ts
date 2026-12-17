// The settings of this device (ticket 62): the theme, the density and the layout (the inspector
// shown or hidden, the split between the 2D and the 3D pane), kept in localStorage. The language
// has its own key (ticket 39: i18n.svelte.ts). Without localStorage they stay for the session.
import type { DensitySetting, Theme } from '@toile/ui';
import { DEFAULT_SPLIT } from './layout/split.js';
import type { Memory } from './pwa/persistence.svelte.js';

export const THEME_KEY = 'toile.theme';
export const DENSITY_KEY = 'toile.density';
export const INSPECTOR_KEY = 'toile.inspector';
export const SPLIT_KEY = 'toile.split';

const THEMES: readonly Theme[] = ['light', 'dark'];
const DENSITIES: readonly DensitySetting[] = ['auto', 'compact', 'touch'];

export class DeviceSettings {
  /** Ecru (light) is the default; Nocturne (dark) is for dark rooms. */
  theme: Theme = $state('light');
  /** `auto`: touch density with a finger (a coarse pointer), else compact. */
  density: DensitySetting = $state('auto');
  /** The inspector in a wide window (a column at the right). In a narrow window it is a sheet, closed at the start. */
  inspector = $state(true);
  /** The share of the 2D pane in the split (0 to 1). */
  split = $state(DEFAULT_SPLIT);
  #memory: Memory | null;

  constructor(memory: Memory | null = null) {
    this.#memory = memory;
    const theme = this.#read(THEME_KEY);
    if (THEMES.includes(theme as Theme)) this.theme = theme as Theme;
    const density = this.#read(DENSITY_KEY);
    if (DENSITIES.includes(density as DensitySetting)) this.density = density as DensitySetting;
    if (this.#read(INSPECTOR_KEY) === 'hidden') this.inspector = false;
    const split = Number(this.#read(SPLIT_KEY) ?? NaN);
    if (split > 0 && split < 1) this.split = split;
  }

  setTheme(theme: Theme): void {
    this.theme = theme;
    this.#write(THEME_KEY, theme);
  }

  setDensity(density: DensitySetting): void {
    this.density = density;
    this.#write(DENSITY_KEY, density);
  }

  setInspector(shown: boolean): void {
    this.inspector = shown;
    this.#write(INSPECTOR_KEY, shown ? 'shown' : 'hidden');
  }

  setSplit(split: number): void {
    this.split = split;
    this.#write(SPLIT_KEY, String(Math.round(split * 1000) / 1000));
  }

  #read(key: string): string | null {
    try {
      return this.#memory?.getItem(key) ?? null;
    } catch {
      return null;
    }
  }

  #write(key: string, value: string): void {
    try {
      this.#memory?.setItem(key, value);
    } catch {
      // No localStorage or it is full: the setting stays for this session.
    }
  }
}
