// The parts of the page outside the app that follow the language (ticket 39): the description and
// the web app manifest (its name and description in the language: `manifest.webmanifest` or
// `manifest.vi.webmanifest`). The manifest that the browser reads when the person adds Toile to
// the Home Screen is the one of the language then. `<html lang>` is ToileProvider's (its `locale`).
import { locale, t } from './i18n.svelte.js';

/** The manifest of each language (in public/). */
const MANIFESTS = { en: 'manifest.webmanifest', vi: 'manifest.vi.webmanifest' } as const;

/** Sets the page's language now and after each change. Returns a function that stops it. */
export function followLocale(doc: Document): () => void {
  return $effect.root(() => {
    $effect(() => {
      const current = locale();
      doc.querySelector<HTMLMetaElement>('meta[name="description"]')?.setAttribute('content', t('app.description'));
      const link = doc.querySelector<HTMLLinkElement>('link[rel="manifest"]');
      if (link) link.setAttribute('href', `/${MANIFESTS[current]}`);
    });
  });
}
