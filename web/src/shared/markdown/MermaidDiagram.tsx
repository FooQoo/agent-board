import { useContext, useEffect, useLayoutEffect, useRef, useState, type Ref } from 'react';
import { useTranslation } from 'react-i18next';
import { Lightbox } from '../ui/lightbox/Lightbox';
import { RenderScopeContext } from './renderScope';
import {
  cachedMermaid,
  mermaidThemeFromCss,
  svgElementOf,
  watchPageTheme,
  renderMermaid,
  type MermaidTheme,
  type RenderResult,
} from './mermaid';
import './markdown.css';
import { Spinner } from '@/shared/ui/spinner/Spinner';
import { RowButton } from '@/shared/ui/row-button';

/** The page theme for the diagrams; a new object only when a color of it changes. */
function useMermaidTheme(): MermaidTheme {
  const [theme, setTheme] = useState(() => mermaidThemeFromCss());
  useEffect(() => {
    const update = () => {
      const next = mermaidThemeFromCss();
      setTheme((current) => (current.id === next.id ? current : next));
    };
    const stop = watchPageTheme(update);
    update();
    return stop;
  }, []);
  return theme;
}

/** A block this close to the edge of the scrolling area (in pixels) is drawn before it is seen. */
export const MERMAID_ROOT_MARGIN = 600;

/**
 * True once `element` has come within `MERMAID_ROOT_MARGIN` pixels of `root` (the page viewport when
 * null) and stays true after that. Always true when `active` is false or the browser cannot observe.
 */
function useNearViewport(
  element: HTMLElement | null,
  root: HTMLElement | null,
  active: boolean,
): boolean {
  const [near, setNear] = useState(false);
  useEffect(() => {
    if (!active || near || element === null) return;
    if (typeof IntersectionObserver === 'undefined') {
      setNear(true);
      return;
    }
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) setNear(true);
      },
      { root, rootMargin: `${MERMAID_ROOT_MARGIN}px 0px` },
    );
    observer.observe(element);
    return () => observer.disconnect();
  }, [active, near, element, root]);
  return !active || near;
}

/** A drawn diagram placed in a span as nodes; the span is the only element it adds. */
function DrawnSvg({ svg, className }: { svg: string; className: string }) {
  const host = useRef<HTMLSpanElement>(null);
  useLayoutEffect(() => {
    const target = host.current;
    if (target === null) return;
    const node = svgElementOf(svg);
    if (node === null) target.replaceChildren();
    else target.replaceChildren(node);
  }, [svg]);
  return <span ref={host} className={className} />;
}

/** What the diagram area shows: the drawing is still running, it is drawn, or it was refused. */
export type MermaidViewState =
  | { status: 'loading' }
  | { status: 'failed'; message: string }
  | { status: 'drawn'; svg: string };

/** The view state of a finished or unfinished drawing. `null` means the drawing has not finished. */
export function mermaidViewStateOf(result: RenderResult | null): MermaidViewState {
  if (result === null) return { status: 'loading' };
  if (!result.ok) return { status: 'failed', message: result.message };
  return { status: 'drawn', svg: result.svg };
}

/**
 * The presentation of one Mermaid block in each state. It takes the state as given, so every state can
 * be shown on its own. A wrong notation shows one line of the error and the source, so the text can still
 * be read and corrected. A drawn diagram opens enlarged on a press.
 */
export function MermaidDiagramView({
  source,
  state,
  figureRef,
}: {
  source: string;
  state: MermaidViewState;
  /** The figure of the diagram, so a caller can observe where it is on the page. */
  figureRef?: Ref<HTMLElement>;
}) {
  const { t } = useTranslation();
  const [enlarged, setEnlarged] = useState(false);

  if (state.status === 'loading') {
    return (
      <figure ref={figureRef} className="md-mermaid md-mermaid--loading" aria-busy="true">
        <Spinner className="spinner-ui--centered" label={t('markdown.diagramLoading')} />
      </figure>
    );
  }

  if (state.status === 'failed') {
    return (
      <figure ref={figureRef} className="md-mermaid md-mermaid--error">
        <p className="md-mermaid__status" role="alert">
          {t('markdown.diagramError', { message: state.message })}
        </p>
        <pre className="md-mermaid__source">
          <code>{source}</code>
        </pre>
      </figure>
    );
  }

  return (
    <>
      <figure ref={figureRef} className="md-mermaid">
        <RowButton
          type="button"
          className="md-mermaid__open"
          aria-label={t('markdown.enlargeDiagram')}
          onClick={() => setEnlarged(true)}
        >
          <DrawnSvg className="md-mermaid__svg" svg={state.svg} />
        </RowButton>
      </figure>
      {enlarged && (
        <Lightbox label={t('markdown.enlargeDiagram')} onClose={() => setEnlarged(false)}>
          <DrawnSvg className="lightbox__diagram" svg={state.svg} />
        </Lightbox>
      )}
    </>
  );
}

/**
 * A Mermaid block drawn with the page's theme. The drawing runs once per source and theme, and a drawing
 * that is still kept is shown at once when the block is mounted again. Inside a scope that defers (a block
 * of kind `mermaid`) nothing is drawn until the block is near the viewport and fully received.
 */
export function MermaidDiagram({ source }: { source: string }) {
  const theme = useMermaidTheme();
  const scope = useContext(RenderScopeContext);
  const [figure, setFigure] = useState<HTMLElement | null>(null);
  const near = useNearViewport(figure, scope.scrollParent, scope.deferMermaid);
  const enabled = near && scope.complete;
  const [drawn, setDrawn] = useState<{
    source: string;
    theme: MermaidTheme;
    result: RenderResult;
  } | null>(null);

  useEffect(() => {
    if (!enabled) return;
    let current = true;
    void renderMermaid(source, theme).then((result) => {
      if (current) setDrawn({ source, theme, result });
    });
    return () => {
      current = false;
    };
  }, [enabled, source, theme]);

  const result =
    drawn !== null && drawn.source === source && drawn.theme === theme
      ? drawn.result
      : enabled
        ? cachedMermaid(source, theme)
        : null;

  return (
    <MermaidDiagramView source={source} state={mermaidViewStateOf(result)} figureRef={setFigure} />
  );
}
