// The public entry of the lamp feature. A placeholder until the Lamp screen lands.
import { createElement } from 'react';
import { useTranslation } from 'react-i18next';

/** The Lamp screen: the status of the coding agent sessions on this computer. */
export function LampScreen({ variant }: { variant: 'desktop' | 'phone' }) {
  const { t } = useTranslation();
  return createElement(
    'section',
    { className: 'lamp-screen', 'data-variant': variant, 'aria-label': t('lamp.title') },
    createElement('p', null, t('lamp.placeholder')),
  );
}
