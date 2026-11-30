import { useTranslation } from 'react-i18next';
import type { ExternalProvider } from '../../shared/api/providers';

/**
 * The external providers the user registered, with a warning for each registration that has an
 * argument approving every action, and the note that a provider's terms are the user's own
 * business with that provider. Nothing is shown while no provider is registered.
 */
export function ExternalProviders({ providers }: { providers: ExternalProvider[] }) {
  const { t } = useTranslation();
  if (providers.length === 0) return null;
  return (
    <section
      className="agent-settings__providers"
      aria-label={t('agentConnection.providers.title')}
    >
      <h3>{t('agentConnection.providers.title')}</h3>
      <ul className="agent-settings__provider-list">
        {providers.map((provider) => (
          <li key={provider.id}>
            <strong>{provider.label}</strong>
            {provider.autoApproveArgs.length > 0 && (
              <p role="alert" className="agent-settings__warning">
                {t('agentConnection.providers.autoApprove', {
                  label: provider.label,
                  args: provider.autoApproveArgs.join(', '),
                })}
              </p>
            )}
          </li>
        ))}
      </ul>
      <p className="agent-settings__note">{t('agentConnection.providers.terms')}</p>
    </section>
  );
}
