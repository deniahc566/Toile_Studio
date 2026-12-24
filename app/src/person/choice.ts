// What stands in the 3D view (v2 ticket 22): a person or the mannequin, the person's skin tone and
// a woman's hair. Kept on this device with the view settings.

export type ModelChoice = 'person' | 'mannequin';
export type SkinTone = 'light' | 'medium' | 'tan' | 'deep';
/** A woman's hair; a man has one style. */
export type HairStyle = 'bun' | 'ponytail';

export interface PersonChoice {
  model: ModelChoice;
  tone: SkinTone;
  hair: HairStyle;
}

export const MODELS: readonly ModelChoice[] = ['person', 'mannequin'];
export const SKIN_TONES: readonly SkinTone[] = ['light', 'medium', 'tan', 'deep'];
export const HAIR_STYLES: readonly HairStyle[] = ['bun', 'ponytail'];

export const DEFAULT_PERSON: PersonChoice = { model: 'person', tone: 'light', hair: 'bun' };

/**
 * What each tone multiplies the painted skin's color by (linear RGB). The base layer keeps its
 * color.
 */
export const TONE_FACTORS: Record<SkinTone, readonly [number, number, number]> = {
  light: [1, 1, 1],
  medium: [0.74, 0.65, 0.58],
  tan: [0.47, 0.37, 0.33],
  deep: [0.22, 0.175, 0.17],
};
