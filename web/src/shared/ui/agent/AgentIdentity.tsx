import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { roleChoiceOf, type Agent } from '../../model/agents';
import { useToolLabel } from './useToolLabel';
import './agent.css';

export function AgentAvatar({ id, name }: Pick<Agent, 'id' | 'name'>) {
  const number = Number(id.slice(2));
  const hue = Number.isFinite(number) ? (number * 137.5 + 85) % 360 : 220;
  const letter = Array.from(name)[0] ?? '';
  // Latin letters and digits are centered by their cap height; CJK glyphs fill the em box and
  // are already centered by it.
  const capped = /^[\p{Script=Latin}\p{N}]/u.test(letter);
  return (
    <span
      aria-hidden="true"
      className="agent-avatar"
      style={{ '--agent-hue': hue } as CSSProperties}
    >
      <span
        className={capped ? 'agent-avatar__glyph agent-avatar__glyph--cap' : 'agent-avatar__glyph'}
      >
        {letter}
      </span>
    </span>
  );
}

export function AgentIdentity({ agent }: { agent: Agent }) {
  const { t } = useTranslation();
  const toolLabel = useToolLabel(agent.tool);
  const role = roleChoiceOf(agent.roles);
  // The tool and the role, each left out while the agent has none.
  const details = [
    agent.tool ? toolLabel : '',
    role === 'none' ? '' : t(`agentConnection.role.${role}`),
  ].filter(Boolean);
  return (
    <span className="agent-identity">
      <AgentAvatar {...agent} />
      <span className="agent-identity__text">
        <strong>{agent.name}</strong>
        <span>{details.join(' · ')}</span>
      </span>
      <span className="agent-identity__status">
        {t(agent.connection ? 'agentConnection.connected' : 'agentConnection.disconnected')}
      </span>
    </span>
  );
}
