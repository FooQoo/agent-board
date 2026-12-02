import type { DetailBlock } from '../../../shared/data/core';
import type { MarkdownBlockData } from '../../../shared/markdown/model/blocks';

/** The blocks of a Detail as the Markdown renderer takes them. */
export function markdownBlocksOf(blocks: readonly DetailBlock[]): MarkdownBlockData[] {
  return blocks.map((block, index) => ({
    id: String(index),
    kind: block.kind,
    source: block.text,
    ...(block.images ? { images: block.images } : {}),
  }));
}

/**
 * The blocks without the document's first `# ` heading when it equals `title`. Display only: the
 * document itself is not changed. Any other first line, or a different title, leaves the blocks as they are.
 */
export function withoutLeadingTitle(
  blocks: readonly DetailBlock[],
  title: string | undefined,
): readonly DetailBlock[] {
  if (title === undefined) return blocks;
  const index = blocks.findIndex((block) => block.kind === 'markdown' && block.text.trim() !== '');
  if (index < 0) return blocks;
  const first = blocks[index];
  if (first === undefined) return blocks;
  const match = /^\s*#[ \t]+([^\n]*?)[ \t]*#*[ \t]*(?:\r?\n|$)/.exec(first.text);
  if (match === null || (match[1] ?? '').trim() !== title.trim()) return blocks;
  const rest = first.text.slice(match[0].length).replace(/^\s*\n/, '');
  const kept = rest.trim() === '' ? [] : [{ ...first, text: rest }];
  return [...blocks.slice(0, index), ...kept, ...blocks.slice(index + 1)];
}
