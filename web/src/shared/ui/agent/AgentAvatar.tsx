import type { CSSProperties } from 'react';
import type { AssignedAgent } from '../../model/types';
import './agent.css';

/** The round initial of an agent, in a hue made from its id. */
export function AgentAvatar({ id, name }: Pick<AssignedAgent, 'id' | 'name'>) {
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
