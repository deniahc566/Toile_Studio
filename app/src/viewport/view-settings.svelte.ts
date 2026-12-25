// The view settings: how the person likes to see Toile, kept on this device (localStorage, one JSON
// value), not in the project and not in undo: the model of the 3D view (v2 ticket 22: a person,
// the default, or the mannequin, the person's skin tone and a woman's hair), the fit map of the 3D
// view (ticket 33, off by default), and since ticket 62 the theme, the density and the layout (the inspector shown or
// hidden in a wide window, the split between the 2D and the 3D pane). The language has its own
// key (ticket 39: i18n.svelte.ts). A setting that cannot be read (no localStorage, a damaged or
// unknown value) has its default; a setting that cannot be saved stays for the session.
import type { DensitySetting, Theme } from '@toile/ui';
import { DEFAULT_SPLIT } from '../layout/split.js';
import { DEFAULT_PERSON, HAIR_STYLES, MODELS, SKIN_TONES, type HairStyle, type ModelChoice, type PersonChoice, type SkinTone } from '../person/choice.js';
import { localMemory, type Memory } from '../pwa/persistence.svelte.js';

export const VIEW_SETTINGS_KEY = 'toile.view-settings';

const THEMES: readonly unknown[] = ['light', 'dark'] satisfies Theme[];
const DENSITIES: readonly unknown[] = ['auto', 'compact', 'touch'] satisfies DensitySetting[];

/** The saved shape (JSON). */
interface Saved {
  fitMap?: unknown;
  theme?: unknown;
  density?: unknown;
  inspector?: unknown;
  split?: unknown;
  model?: unknown;
  tone?: unknown;
  hair?: unknown;
}

export class ViewSettings {
  /** The 3D view colors the cloth by its strain (ticket 33). */
  fitMap = $state(false);
  /** Ecru (light) is the default; Nocturne (dark) is for dark rooms. */
  theme: Theme = $state('light');
  /** `auto`: touch density with a finger (a coarse pointer), else compact. */
  density: DensitySetting = $state('auto');
  /** The inspector in a wide window (a column at the right). In a narrow window it is a sheet, closed at the start. */
  inspector = $state(true);
  /** The share of the 2D pane in the split (0 to 1). */
  split = $state(DEFAULT_SPLIT);
  /** What stands in the 3D view (v2 ticket 22). */
  model: ModelChoice = $state(DEFAULT_PERSON.model);
  tone: SkinTone = $state(DEFAULT_PERSON.tone);
  hair: HairStyle = $state(DEFAULT_PERSON.hair);

  #memory: Memory | null;

  /** `memory`: where the settings are kept (localStorage by default; null: nowhere). */
  constructor(memory: Memory | null = typeof window === 'undefined' ? null : localMemory()) {
    this.#memory = memory;
    const saved = this.#read();
    this.fitMap = saved.fitMap === true;
    if (THEMES.includes(saved.theme)) this.theme = saved.theme as Theme;
    if (DENSITIES.includes(saved.density)) this.density = saved.density as DensitySetting;
    this.inspector = saved.inspector !== false;
    if (typeof saved.split === 'number' && saved.split > 0 && saved.split < 1) this.split = saved.split;
    if (MODELS.includes(saved.model as ModelChoice)) this.model = saved.model as ModelChoice;
    if (SKIN_TONES.includes(saved.tone as SkinTone)) this.tone = saved.tone as SkinTone;
    if (HAIR_STYLES.includes(saved.hair as HairStyle)) this.hair = saved.hair as HairStyle;
  }

  get personChoice(): PersonChoice {
    return { model: this.model, tone: this.tone, hair: this.hair };
  }

  setModel(model: ModelChoice): void {
    this.model = model;
    this.#save();
  }

  setTone(tone: SkinTone): void {
    this.tone = tone;
    this.#save();
  }

  setHair(hair: HairStyle): void {
    this.hair = hair;
    this.#save();
  }

  setFitMap(on: boolean): void {
    this.fitMap = on;
    this.#save();
  }

  setTheme(theme: Theme): void {
    this.theme = theme;
    this.#save();
  }

  setDensity(density: DensitySetting): void {
    this.density = density;
    this.#save();
  }

  setInspector(shown: boolean): void {
    this.inspector = shown;
    this.#save();
  }

  setSplit(split: number): void {
    this.split = Math.round(split * 1000) / 1000;
    this.#save();
  }

  #read(): Saved {
    try {
      const value = JSON.parse(this.#memory?.getItem(VIEW_SETTINGS_KEY) ?? '{}') as unknown;
      return value && typeof value === 'object' ? (value as Saved) : {};
    } catch {
      return {};
    }
  }

  #save(): void {
    const { fitMap, theme, density, inspector, split, model, tone, hair } = this;
    try {
      this.#memory?.setItem(VIEW_SETTINGS_KEY, JSON.stringify({ ...this.#read(), fitMap, theme, density, inspector, split, model, tone, hair }));
    } catch {
      // No localStorage (some private modes) or it is full: the setting stays for this session.
    }
  }
}
