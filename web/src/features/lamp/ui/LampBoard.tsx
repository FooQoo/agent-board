import { useLayoutEffect, useRef, useState } from 'react';
import { useHiddenCards } from '../hidden';
import { XIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import {
  type Duration,
  duration,
  isAged,
  type LampSession,
  layout,
  nameOf,
  sessionKey,
  subagentKinds,
} from '../model';
import './lamp.css';

export type LampScreenVariant = 'desktop' | 'phone';
/** Whether the live feed is up. */
export type LampConnection = 'connecting' | 'live' | 'offline';

export interface LampBoardProps {
  sessions: LampSession[];
  /** The time now, on the server's clock, in Unix milliseconds. */
  now: number;
  variant: LampScreenVariant;
  connection: LampConnection;
}

const SOURCES: Record<string, string> = { 'claude-code': 'Claude', codex: 'Codex' };

/** The size of an element, kept current. */
function useSize<T extends HTMLElement>() {
  const ref = useRef<T>(null);
  const [size, setSize] = useState({ width: 0, height: 0 });
  useLayoutEffect(() => {
    const element = ref.current;
    if (!element) return;
    const measure = () =>
      setSize((old) =>
        old.width === element.clientWidth && old.height === element.clientHeight
          ? old
          : { width: element.clientWidth, height: element.clientHeight },
      );
    measure();
    if (typeof ResizeObserver === 'undefined') return;
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  return [ref, size] as const;
}

/**
 * The status board of the agents' chats: yellow cards wait for the person, green ones are done,
 * dark blue ones work. Stopped cards dim after five minutes. The cards fill the space, and the
 * text of each card is as large as its box allows.
 */
export function LampBoard({ sessions: all, now, variant, connection }: LampBoardProps) {
  const { t } = useTranslation();
  const [ref, size] = useSize<HTMLDivElement>();
  const { visible: sessions, hiddenCount, hideCard, showAll } = useHiddenCards(all);
  const lines = layout(sessions, now, size.width || 1, size.height || 1);
  const mixed = new Set(sessions.map((s) => s.source)).size > 1;
  const empty = sessions.length === 0;
  return (
    <section className={`lamp lamp--${variant}`} aria-label={t('lamp.title')}>
      <div className="lamp__cards" ref={ref}>
        {empty ? (
          <p className="lamp__empty">
            {connection === 'live' ? t('lamp.empty') : t(`lamp.${connection}`)}
          </p>
        ) : (
          lines.map((line) => (
            <div
              key={line.cards.map(sessionKey).join('|')}
              className="lamp__line"
              style={{ flexGrow: line.weight }}
            >
              {line.cards.map((s) => (
                <LampCard
                  key={sessionKey(s)}
                  session={s}
                  now={now}
                  mixed={mixed}
                  onHide={() => hideCard(sessionKey(s))}
                />
              ))}
            </div>
          ))
        )}
      </div>
      {hiddenCount > 0 ? (
        <Button variant="ghost" size="s" className="lamp__hidden" onClick={showAll}>
          {t('lamp.hidden', { count: hiddenCount })}
        </Button>
      ) : null}
      {!empty && connection !== 'live' ? (
        <p className="lamp__connection" role="status">
          {t(`lamp.${connection}`)}
        </p>
      ) : null}
    </section>
  );
}

function useDurationText() {
  const { t } = useTranslation();
  return (ms: number) => {
    const d: Duration = duration(ms);
    if (d.unit === 'hours') return t('lamp.hours', { hours: d.hours, minutes: d.minutes });
    return t(`lamp.${d.unit}`, { count: d.count });
  };
}

function LampCard({
  session: s,
  now,
  mixed,
  onHide,
}: {
  session: LampSession;
  now: number;
  mixed: boolean;
  onHide: () => void;
}) {
  const { t } = useTranslation();
  const time = useDurationText();
  const ref = useRef<HTMLDivElement>(null);
  const nameRef = useRef<HTMLDivElement>(null);
  const boxRef = useRef<HTMLDivElement>(null);
  const working = s.state === 'working';
  const name = nameOf(s);
  const source = SOURCES[s.source] ?? s.source;
  const where = s.title ? s.project : s.session.slice(0, 4);
  // From the request to now, waits included. A finished chat's total stands still.
  const total = t('lamp.total', { time: time((s.state === 'done' ? s.since : now) - s.startedAt) });
  // First seen when it was already done: how long it took is not known.
  const unseen = s.state === 'done' && s.since === s.startedAt;
  const elapsed = working ? total : t('lamp.ago', { time: time(now - s.since) });
  const reason = s.reason
    ? t(`lamp.reason.${s.reason}`, {
        what: s.detail ?? '',
        context: s.detail ? 'named' : undefined,
      })
    : (s.detail ?? '');
  const why = [s.agent, reason].filter(Boolean).join(': ');
  const detail = [working && s.title ? s.project : null, why].filter(Boolean).join(' · ');
  const kinds = subagentKinds(s);
  const subagents =
    kinds.length === 0
      ? ''
      : t('lamp.subagents', {
          count: s.subagents.length,
          kinds: kinds
            .map(([kind, n]) => (n > 1 ? `${kind}×${n}` : kind))
            .join(t('lamp.separator')),
        });
  const aged = isAged(s, now);
  // The card melts away first, then leaves the board.
  const [leaving, setLeaving] = useState(false);
  const leave = () => {
    if (leaving) return;
    setLeaving(true);
    window.setTimeout(onHide, 260);
  };

  useFitText(ref, boxRef, nameRef, working, name);

  return (
    <div
      ref={ref}
      className={`lamp-card lamp-card--${s.state}${aged ? ' lamp-card--aged' : ''}${leaving ? ' lamp-card--leaving' : ''}`}
      data-state={s.state}
    >
      <Button
        variant="ghost"
        size="l"
        iconOnly
        className="lamp-card__close"
        aria-label={`${t('lamp.dismiss')}: ${name}`}
        onClick={leave}
      >
        <XIcon aria-hidden className="size-6" strokeWidth={2.75} />
      </Button>
      {working ? null : (
        <div className="lamp-card__label">
          <span className="lamp-card__state">{t(`lamp.state.${s.state}`)}</span>
          <span className="lamp-card__where"> · {where}</span>
          {mixed ? <span className="lamp-card__source">{source}</span> : null}
        </div>
      )}
      <div className="lamp-card__name" ref={boxRef}>
        <div className="lamp-card__title" ref={nameRef}>
          {name}
        </div>
      </div>
      <div className="lamp-card__row">
        <div className="lamp-card__detail">
          {working && mixed ? <span className="lamp-card__source">{source}</span> : null}
          {detail}
        </div>
        <div className="lamp-card__elapsed">{elapsed}</div>
      </div>
      <div className="lamp-card__row lamp-card__more">
        <div className="lamp-card__subs">{subagents}</div>
        <div className="lamp-card__total">{working || unseen ? '' : total}</div>
      </div>
    </div>
  );
}

/**
 * Sizes a card's text to its box: the small lines by the box, then the name as large as the rest
 * of the box allows, on more than one line when that makes it larger.
 */
function useFitText(
  card: React.RefObject<HTMLDivElement | null>,
  box: React.RefObject<HTMLDivElement | null>,
  name: React.RefObject<HTMLDivElement | null>,
  working: boolean,
  text: string,
) {
  useLayoutEffect(() => {
    const el = card.current;
    const boxEl = box.current;
    const nameEl = name.current;
    if (!el || !boxEl || !nameEl) return;
    // A new name is measured again: its box may not change size.
    nameEl.dataset.fitted = text;
    const fitText = () => {
      const { clientWidth: w, clientHeight: h } = el;
      if (w === 0 || h === 0) return;
      const small = working ? Math.min(h * 0.17, w * 0.041) : Math.min(h * 0.115, w * 0.048);
      el.style.fontSize = `${Math.max(11, Math.min(small, 60))}px`;
      el.classList.remove('lamp-card--tight', 'lamp-card--tiny');
      // In a very small card the name matters most: drop the last line, then the rest.
      for (const level of ['lamp-card--tight', 'lamp-card--tiny']) {
        if (boxEl.clientHeight >= 16) break;
        el.classList.add(level);
      }
      const fits = (px: number) => {
        nameEl.style.fontSize = `${px}px`;
        return nameEl.scrollWidth <= boxEl.clientWidth && nameEl.offsetHeight <= boxEl.clientHeight;
      };
      nameEl.classList.remove('lamp-card__title--clip');
      let low = 12;
      let high = Math.max(low, Math.min(boxEl.clientHeight / 1.16, w * 0.17));
      while (high - low > 1) {
        const middle = (low + high) / 2;
        if (fits(middle)) low = middle;
        else high = middle;
      }
      const size = Math.floor(low * 0.98);
      nameEl.style.fontSize = `${size}px`;
      const over =
        nameEl.scrollWidth > boxEl.clientWidth || nameEl.offsetHeight > boxEl.clientHeight;
      nameEl.classList.toggle('lamp-card__title--clip', over || nameEl.offsetHeight < size * 1.7);
    };
    fitText();
    if (typeof ResizeObserver === 'undefined') return;
    const observer = new ResizeObserver(fitText);
    observer.observe(el);
    return () => observer.disconnect();
  }, [card, box, name, working, text]);
}
