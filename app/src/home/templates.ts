// The template cards of the home screen and of the editor's Templates tab (v2, ticket 03). A card
// starts a new design in a new project: the T-shirt is the garment template of ticket 01 (its
// pieces are made from the template; the toolbar sets its size and options); the sample bodice
// stays for now; "Blank pattern" starts an empty project in the advanced editor (the MVP's way:
// draw the pieces).
import type { MessageKey } from '../i18n/i18n.svelte.js';

/** The flat drawing of a card (GarmentPicture.svelte). */
export type GarmentKind = 'tshirt' | 'shirt' | 'skirt' | 'dress' | 'leggings' | 'waistcoat' | 'jacket' | 'bodice' | 'blank';

export type TemplateId = 'tshirt' | 'shirt' | 'a-line-skirt' | 'shift-dress' | 'leggings' | 'waistcoat' | 'jacket' | 'sample-bodice' | 'blank';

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
  { id: 'tshirt', name: 'template.tshirt', description: 'template.tshirtText', picture: 'tshirt', opens: 'design' },
  { id: 'shirt', name: 'template.shirt', description: 'template.shirtText', picture: 'shirt', opens: 'design' },
  { id: 'a-line-skirt', name: 'template.a-line-skirt', description: 'template.a-line-skirtText', picture: 'skirt', opens: 'design' },
  { id: 'shift-dress', name: 'template.shift-dress', description: 'template.shift-dressText', picture: 'dress', opens: 'design' },
  { id: 'leggings', name: 'template.leggings', description: 'template.leggingsText', picture: 'leggings', opens: 'design' },
  { id: 'waistcoat', name: 'template.waistcoat', description: 'template.waistcoatText', picture: 'waistcoat', opens: 'design' },
  { id: 'jacket', name: 'template.jacket', description: 'template.jacketText', picture: 'jacket', opens: 'design' },
  { id: 'sample-bodice', name: 'sample.bodice', description: 'template.bodiceText', picture: 'bodice', opens: 'design' },
  { id: 'blank', name: 'template.blank', description: 'template.blankText', picture: 'blank', opens: 'advanced' },
];

/** What a card does to the projects: a design of a garment template (its id, "t-shirt"), the sample bodice, or an empty project. */
export interface TemplateHost {
  newFromTemplate(template: string): boolean;
  openSample(key: string): boolean;
  newProject(): boolean;
}

/** Starts the design of `card` in a new project. False if it cannot (the engine is not ready, or the card is not available). */
export function startTemplate(card: TemplateCard, host: TemplateHost): boolean {
  if (card.soon) return false;
  switch (card.id) {
    case 'tshirt':
      return host.newFromTemplate('t-shirt');
    case 'shirt':
    case 'a-line-skirt':
    case 'shift-dress':
    case 'leggings':
    case 'waistcoat':
    case 'jacket':
      return host.newFromTemplate(card.id);
    case 'sample-bodice':
      return host.openSample('bodice');
    case 'blank':
      return host.newProject();
    default:
      return false;
  }
}
