// Clean frontmatter-preserving Markdown split & HTML -> Markdown serializer
// for zero-flash Word-like direct editing inside the A4 document drawer.

export interface SplitFrontmatter {
  frontmatter: string;
  body: string;
}

const FRONTMATTER_RE = /^(---\r?\n[\s\S]*?\r?\n---\r?\n?)/;

export function splitFrontmatter(markdown: string): SplitFrontmatter {
  const normalized = markdown.replace(/\r\n/g, '\n');
  const match = FRONTMATTER_RE.exec(normalized);
  if (!match) {
    return { frontmatter: '', body: normalized };
  }
  return {
    frontmatter: match[1].endsWith('\n') ? match[1] : `${match[1]}\n`,
    body: normalized.slice(match[1].length).replace(/^\n+/, ''),
  };
}

function escapeInlineCode(text: string): string {
  if (!text.includes('`')) return `\`${text}\``;
  const maxRun = Math.max(...(text.match(/`+/g) ?? ['`']).map((s) => s.length));
  const fence = '`'.repeat(maxRun + 1);
  return `${fence} ${text} ${fence}`;
}

function serializeInline(node: Node): string {
  if (node.nodeType === Node.TEXT_NODE) {
    return (node.nodeValue ?? '').replace(/\u200B/g, '');
  }
  if (node.nodeType !== Node.ELEMENT_NODE) {
    return '';
  }
  const el = node as HTMLElement;
  const tag = el.tagName.toLowerCase();

  if (tag === 'br') return '\n';
  if (tag === 'code') {
    return escapeInlineCode(el.textContent ?? '');
  }

  const inner = Array.from(el.childNodes).map(serializeInline).join('');

  if (tag === 'strong' || tag === 'b') {
    return inner.trim() ? `**${inner}**` : inner;
  }
  if (tag === 'em' || tag === 'i') {
    return inner.trim() ? `*${inner}*` : inner;
  }
  if (tag === 'del' || tag === 's') {
    return inner.trim() ? `~~${inner}~~` : inner;
  }
  if (tag === 'a') {
    const href = el.getAttribute('href') ?? '';
    return href ? `[${inner || href}](${href})` : inner;
  }
  return inner;
}

function serializeList(listEl: HTMLElement, ordered: boolean, depth: number): string {
  const indent = '  '.repeat(depth);
  const lines: string[] = [];
  let idx = 1;
  for (const child of Array.from(listEl.children)) {
    if (child.tagName.toLowerCase() !== 'li') continue;
    const inlineParts: string[] = [];
    const nestedParts: string[] = [];
    for (const sub of Array.from(child.childNodes)) {
      if (sub.nodeType === Node.ELEMENT_NODE) {
        const subTag = (sub as HTMLElement).tagName.toLowerCase();
        if (subTag === 'ul') {
          nestedParts.push(serializeList(sub as HTMLElement, false, depth + 1));
          continue;
        }
        if (subTag === 'ol') {
          nestedParts.push(serializeList(sub as HTMLElement, true, depth + 1));
          continue;
        }
      }
      inlineParts.push(serializeInline(sub));
    }
    const marker = ordered ? `${idx++}.` : '-';
    const text = inlineParts.join('').replace(/\n+/g, ' ').trim();
    lines.push(`${indent}${marker} ${text}`);
    for (const nested of nestedParts) {
      if (nested) lines.push(nested);
    }
  }
  return lines.join('\n');
}

function serializeTable(table: HTMLElement): string {
  const rows = Array.from(table.querySelectorAll('tr')).map((tr) =>
    Array.from(tr.children)
      .filter((c) => {
        const t = c.tagName.toLowerCase();
        return t === 'th' || t === 'td';
      })
      .map((cell) => serializeInline(cell).replace(/\|/g, '\\|').replace(/\n+/g, ' ').trim())
  );
  if (rows.length === 0) return '';
  const width = Math.max(...rows.map((r) => r.length));
  const pad = (r: string[]) => Array.from({ length: width }, (_, i) => r[i] ?? '');
  const head = `| ${pad(rows[0]).join(' | ')} |`;
  const sep = `| ${Array.from({ length: width }, () => '---').join(' | ')} |`;
  const body = rows.slice(1).map((r) => `| ${pad(r).join(' | ')} |`);
  return [head, sep, ...body].join('\n');
}

function serializeBlock(node: Node): string {
  if (node.nodeType === Node.TEXT_NODE) {
    return (node.nodeValue ?? '').replace(/\u200B/g, '').trim();
  }
  if (node.nodeType !== Node.ELEMENT_NODE) return '';

  const el = node as HTMLElement;
  const tag = el.tagName.toLowerCase();

  if (/^h[1-6]$/.test(tag)) {
    const level = Number(tag[1]);
    const text = Array.from(el.childNodes).map(serializeInline).join('').replace(/\n+/g, ' ').trim();
    return text ? `${'#'.repeat(level)} ${text}` : '';
  }

  if (tag === 'hr') return '---';

  if (tag === 'pre') {
    const codeEl = el.querySelector('code');
    const langMatch = codeEl?.className.match(/language-([\w-]+)/);
    const lang = langMatch ? langMatch[1] : '';
    const raw = (codeEl?.textContent ?? el.textContent ?? '').replace(/\u200B/g, '').replace(/\n$/, '');
    const maxRun = Math.max(2, ...(raw.match(/`+/g) ?? []).map((s) => s.length));
    const fence = '`'.repeat(Math.max(3, maxRun + 1));
    return `${fence}${lang}\n${raw}\n${fence}`;
  }

  if (tag === 'blockquote') {
    const inner = Array.from(el.childNodes)
      .map(serializeBlock)
      .filter(Boolean)
      .join('\n\n');
    if (!inner) return '';
    return inner
      .split('\n')
      .map((line) => (line ? `> ${line}` : '>'))
      .join('\n');
  }

  if (tag === 'ul') return serializeList(el, false, 0);
  if (tag === 'ol') return serializeList(el, true, 0);
  if (tag === 'table') return serializeTable(el);

  if (tag === 'p' || tag === 'div') {
    // Handle nested block elements created by browser Enter behavior.
    const hasBlockChild = Array.from(el.children).some((c) =>
      ['p', 'div', 'ul', 'ol', 'blockquote', 'pre', 'table', 'hr', 'h1', 'h2', 'h3', 'h4', 'h5', 'h6'].includes(
        c.tagName.toLowerCase()
      )
    );
    if (hasBlockChild) {
      return Array.from(el.childNodes).map(serializeBlock).filter(Boolean).join('\n\n');
    }
    return Array.from(el.childNodes).map(serializeInline).join('').trimEnd();
  }

  return Array.from(el.childNodes).map(serializeInline).join('').trimEnd();
}

export function htmlElementToMarkdown(root: HTMLElement): string {
  const blocks = Array.from(root.childNodes)
    .map(serializeBlock)
    .filter((b) => b.length > 0);
  const body = blocks.join('\n\n').replace(/\n{3,}/g, '\n\n').trimEnd();
  return body ? `${body}\n` : '';
}

export function joinFrontmatter(frontmatter: string, bodyMarkdown: string): string {
  if (!frontmatter) return bodyMarkdown;
  const fm = frontmatter.endsWith('\n') ? frontmatter : `${frontmatter}\n`;
  if (!bodyMarkdown.trim()) return fm;
  return `${fm}\n${bodyMarkdown}`;
}
