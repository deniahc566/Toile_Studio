// The template cards of the home screen and of the editor's Templates tab (v2, ticket 03). A card
// starts a new design in a new project. Until ticket 01 (garment templates) merges, the sample
// bodice stands in for a template, the T-shirt card is shown as coming soon, and "Blank pattern"
// starts an empty project in the advanced editor (the MVP's way: draw the pieces).
import type { MessageKey } from '../i18n/i18n.svelte.js';

/** The flat drawing of a card (GarmentPicture.svelte). */
export type GarmentKind = 'tshirt' | 'bodice' | 'blank';

export type TemplateId = 'tshirt' | 'sample-bodice' | 'blank';

export interface TemplateCard {
  id: TemplateId;
  /** The card's name and its one-line description (keys of the catalogs). */
  name: MessageKey;
  description: MessageKey;
  picture: GarmentKind;
  /** Not available yet: the card shows "Soon" and cannot be chosen. */
  soon?: boolean;
  /** The screen that the new design opens in. */
  opens: 'design' | 'advanced';
}

export const TEMPLATE_CARDS: readonly TemplateCard[] = [
  { id: 'tshirt', name: 'template.tshirt', description: 'template.tshirtText', picture: 'tshirt', soon: true, opens: 'design' },
  { id: 'sample-bodice', name: 'sample.bodice', description: 'template.bodiceText', picture: 'bodice', opens: 'design' },
  { id: 'blank', name: 'template.blank', description: 'template.blankText', picture: 'blank', opens: 'advanced' },
];

/** What a card does to the projects: open the sample bodice, or start an empty project. */
export interface TemplateHost {
  openSample(key: string): boolean;
  newProject(): boolean;
}

/** Starts the design of `card` in a new project. False if it cannot (the engine is not ready, or the card is not available). */
export function startTemplate(card: TemplateCard, host: TemplateHost): boolean {
  if (card.soon) return false;
  switch (card.id) {
    case 'sample-bodice':
      return host.openSample('bodice');
    case 'blank':
      return host.newProject();
    default:
      return false;
  }
}
