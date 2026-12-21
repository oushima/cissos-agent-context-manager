// Conventional Markdown keyboard input rules & shortcuts for the A4 WYSIWYG
// contenteditable editor (headings, quotes, lists, fenced code blocks, dividers,
// inline code/bold/italic/strikethrough, Tab indentation, and Mod+* shortcuts).

export interface EditorActions {
  formatDoc: (cmd: string, value?: string) => void;
  toggleBlock: (tag: 'h1' | 'h2' | 'h3' | 'blockquote') => void;
  wrapInlineCode: () => void;
  insertCodeBlock: (lang?: string) => void;
  notifyChanged: () => void;
}

const BLOCK_TAGS = new Set(['p', 'div', 'h1', 'h2', 'h3', 'h4', 'h5', 'h6', 'li', 'blockquote', 'pre']);

function getSelectionInEditor(editor: HTMLElement): { sel: Selection; range: Range } | null {
  const sel = window.getSelection();
  if (!sel || sel.rangeCount === 0) return null;
  const range = sel.getRangeAt(0);
  if (!editor.contains(range.startContainer) || !editor.contains(range.endContainer)) {
    return null;
  }
  return { sel, range };
}

function closestBlock(node: Node, editor: HTMLElement): HTMLElement | null {
  let cur: Node | null = node.nodeType === Node.TEXT_NODE ? node.parentElement : node;
  while (cur && cur !== editor) {
    if (cur instanceof HTMLElement && BLOCK_TAGS.has(cur.tagName.toLowerCase())) {
      return cur;
    }
    cur = cur.parentNode;
  }
  return null;
}

function setCaret(node: Node, offset: number): void {
  const sel = window.getSelection();
  if (!sel) return;
  const r = document.createRange();
  r.setStart(node, offset);
  r.collapse(true);
  sel.removeAllRanges();
  sel.addRange(r);
}

function placeCaretInsideEmptyBlock(el: HTMLElement): void {
  if (!el.firstChild) {
    el.appendChild(document.createElement('br'));
  }
  setCaret(el, 0);
}

function textBeforeCaretInBlock(range: Range, block: HTMLElement): string {
  const probe = document.createRange();
  probe.setStart(block, 0);
  probe.setEnd(range.startContainer, range.startOffset);
  return probe.toString().replace(/\u200B/g, '');
}

function extractTrailingFragment(range: Range, block: HTMLElement): DocumentFragment {
  const tail = document.createRange();
  tail.setStart(range.endContainer, range.endOffset);
  tail.setEnd(block, block.childNodes.length);
  return tail.extractContents();
}

export function createCodeBlockElement(lang = '', initialText = ''): { pre: HTMLElement; code: HTMLElement; textNode: Text } {
  const pre = document.createElement('pre');
  const code = document.createElement('code');
  const cleanLang = lang.replace(/[^a-zA-Z0-9_+-]/g, '');
  if (cleanLang) {
    code.className = `language-${cleanLang}`;
  }
  const textNode = document.createTextNode(initialText ? `${initialText}\n` : '\n');
  code.appendChild(textNode);
  pre.appendChild(code);
  return { pre, code, textNode };
}

function exitBlockAfter(target: HTMLElement): void {
  const p = document.createElement('p');
  p.appendChild(document.createElement('br'));
  target.insertAdjacentElement('afterend', p);
  setCaret(p, 0);
}

function replaceBlock(block: HTMLElement, editor: HTMLElement, next: HTMLElement): void {
  if (block === editor) {
    editor.appendChild(next);
  } else {
    block.replaceWith(next);
  }
}

function handleInsideCodeBlock(e: KeyboardEvent, editor: HTMLElement, pre: HTMLElement, actions: EditorActions): boolean {
  const info = getSelectionInEditor(editor);
  if (!info) return false;
  const { range } = info;
  const code = pre.querySelector('code') ?? pre;

  // Mod+Enter or Shift+Enter exits the code block cleanly into a new paragraph below.
  if (e.key === 'Enter' && (e.metaKey || e.ctrlKey || e.shiftKey)) {
    e.preventDefault();
    exitBlockAfter(pre);
    actions.notifyChanged();
    return true;
  }

  // Tab inserts two spaces inside code blocks instead of moving focus away.
  if (e.key === 'Tab') {
    e.preventDefault();
    document.execCommand('insertText', false, '  ');
    actions.notifyChanged();
    return true;
  }

  // Backspace on an empty code block converts it back to a normal paragraph.
  if (e.key === 'Backspace' && range.collapsed) {
    const raw = (code.textContent ?? '').replace(/\u200B/g, '');
    if (raw === '' || raw === '\n') {
      e.preventDefault();
      const p = document.createElement('p');
      p.appendChild(document.createElement('br'));
      pre.replaceWith(p);
      setCaret(p, 0);
      actions.notifyChanged();
      return true;
    }
  }

  // Enter inside code block: if the current line is ``` then close & exit the block;
  // otherwise insert a literal newline inside the code block.
  if (e.key === 'Enter') {
    e.preventDefault();
    const before = textBeforeCaretInBlock(range, code);
    const lastNl = before.lastIndexOf('\n');
    const currentLine = lastNl === -1 ? before : before.slice(lastNl + 1);

    if (range.collapsed && currentLine.trim() === '```') {
      // Remove the closing ``` line and move the caret into a paragraph below <pre>.
      const fullText = (code.textContent ?? '').replace(/\u200B/g, '');
      const lineStart = lastNl === -1 ? 0 : lastNl;
      const afterCaret = fullText.slice(before.length);
      const cleaned = `${fullText.slice(0, lineStart)}${afterCaret}`.replace(/^\n/, '');
      code.textContent = cleaned.endsWith('\n') ? cleaned : `${cleaned}\n`;
      exitBlockAfter(pre);
      actions.notifyChanged();
      return true;
    }

    // Insert literal newline inside <code> and keep a trailing sentinel newline so caret advances visually.
    const fullBefore = textBeforeCaretInBlock(range, code);
    const fullText = (code.textContent ?? '').replace(/\u200B/g, '');
    const atEnd = fullBefore.length >= fullText.length;
    document.execCommand('insertText', false, atEnd ? '\n\n' : '\n');
    if (atEnd) {
      // Step caret back one character before the sentinel trailing newline.
      const updated = getSelectionInEditor(editor);
      if (updated && updated.range.startContainer.nodeType === Node.TEXT_NODE && updated.range.startOffset > 0) {
        setCaret(updated.range.startContainer, updated.range.startOffset - 1);
      }
    }
    actions.notifyChanged();
    return true;
  }

  return false;
}

/**
 * Handles conventional Markdown keyboard shortcuts and block triggers on `keydown`.
 * Returns `true` when the event was handled.
 */
export function handleMarkdownKeydown(e: KeyboardEvent, editor: HTMLElement, actions: EditorActions): boolean {
  if (e.isComposing) return false;
  const info = getSelectionInEditor(editor);
  if (!info) return false;
  const { range } = info;
  const mod = e.metaKey || e.ctrlKey;

  // 1. Standard keyboard formatting shortcuts (Cmd/Ctrl + ...)
  if (mod) {
    const key = e.key.toLowerCase();
    if (!e.shiftKey && !e.altKey) {
      if (key === 'b') {
        e.preventDefault();
        actions.formatDoc('bold');
        return true;
      }
      if (key === 'i') {
        e.preventDefault();
        actions.formatDoc('italic');
        return true;
      }
      if (key === 'e' || key === '`') {
        e.preventDefault();
        actions.wrapInlineCode();
        return true;
      }
    }
    if (e.shiftKey && !e.altKey) {
      if (key === 'c') {
        e.preventDefault();
        actions.insertCodeBlock('');
        return true;
      }
      if (key === '.' || key === '>') {
        e.preventDefault();
        actions.toggleBlock('blockquote');
        return true;
      }
      if (key === '7') {
        e.preventDefault();
        actions.formatDoc('insertOrderedList');
        return true;
      }
      if (key === '8') {
        e.preventDefault();
        actions.formatDoc('insertUnorderedList');
        return true;
      }
    }
    if (e.altKey && !e.shiftKey) {
      if (e.code === 'Digit1') {
        e.preventDefault();
        actions.toggleBlock('h1');
        return true;
      }
      if (e.code === 'Digit2') {
        e.preventDefault();
        actions.toggleBlock('h2');
        return true;
      }
      if (e.code === 'Digit3') {
        e.preventDefault();
        actions.toggleBlock('h3');
        return true;
      }
    }
  }

  // 2. Inside a <pre> code block: handle ``` exit, Enter newlines, Tab spaces, empty Backspace.
  const block = closestBlock(range.startContainer, editor);
  const pre = block?.tagName.toLowerCase() === 'pre' ? block : block?.closest('pre') ?? null;
  if (pre instanceof HTMLElement && editor.contains(pre)) {
    return handleInsideCodeBlock(e, editor, pre, actions);
  }

  // 3. Tab / Shift+Tab inside lists indents or outdents cleanly.
  if (e.key === 'Tab' && block?.tagName.toLowerCase() === 'li') {
    e.preventDefault();
    actions.formatDoc(e.shiftKey ? 'outdent' : 'indent');
    return true;
  }

  // 4. Inside a blockquote: Enter on an empty line or Backspace at start exits the quote cleanly.
  const quoteEl = block?.tagName.toLowerCase() === 'blockquote' ? block : block?.closest('blockquote') ?? null;
  if (quoteEl instanceof HTMLElement && editor.contains(quoteEl) && range.collapsed) {
    const activeLine = block && block !== quoteEl ? block : quoteEl;
    const lineText = (activeLine.textContent ?? '').replace(/\u200B/g, '').trim();
    if (e.key === 'Enter' && !e.shiftKey && lineText === '') {
      e.preventDefault();
      if (activeLine !== quoteEl) {
        activeLine.remove();
      }
      if ((quoteEl.textContent ?? '').replace(/\u200B/g, '').trim() === '') {
        const p = document.createElement('p');
        p.appendChild(document.createElement('br'));
        quoteEl.replaceWith(p);
        setCaret(p, 0);
      } else {
        exitBlockAfter(quoteEl);
      }
      actions.notifyChanged();
      return true;
    }
    if (e.key === 'Backspace' && textBeforeCaretInBlock(range, activeLine) === '' && lineText === '') {
      e.preventDefault();
      actions.toggleBlock('blockquote');
      return true;
    }
  }

  if (!range.collapsed) return false;

  // Ensure we work with either the current block or an unwrapped direct text node inside editor.
  const targetBlock = block ?? editor;
  const tag = targetBlock.tagName.toLowerCase();
  const inPlainParagraph = tag === 'p' || tag === 'div' || targetBlock === editor;

  // 5. Block triggers on Space: # / ## / ### / ####, >, -, *, +, 1., ```
  if (e.key === ' ' && inPlainParagraph && !mod && !e.altKey) {
    const before = textBeforeCaretInBlock(range, targetBlock);

    const headingMatch = /^(#{1,4})$/.exec(before);
    if (headingMatch) {
      e.preventDefault();
      const tail = extractTrailingFragment(range, targetBlock);
      const h = document.createElement(`h${headingMatch[1].length}`);
      h.appendChild(tail);
      replaceBlock(targetBlock, editor, h);
      placeCaretInsideEmptyBlock(h);
      actions.notifyChanged();
      return true;
    }

    if (before === '>') {
      e.preventDefault();
      const tail = extractTrailingFragment(range, targetBlock);
      const bq = document.createElement('blockquote');
      const p = document.createElement('p');
      p.appendChild(tail);
      bq.appendChild(p);
      replaceBlock(targetBlock, editor, bq);
      placeCaretInsideEmptyBlock(p);
      actions.notifyChanged();
      return true;
    }

    if (before === '-' || before === '*' || before === '+') {
      e.preventDefault();
      const tail = extractTrailingFragment(range, targetBlock);
      const ul = document.createElement('ul');
      const li = document.createElement('li');
      li.appendChild(tail);
      ul.appendChild(li);
      replaceBlock(targetBlock, editor, ul);
      placeCaretInsideEmptyBlock(li);
      actions.notifyChanged();
      return true;
    }

    if (before === '1.') {
      e.preventDefault();
      const tail = extractTrailingFragment(range, targetBlock);
      const ol = document.createElement('ol');
      const li = document.createElement('li');
      li.appendChild(tail);
      ol.appendChild(li);
      replaceBlock(targetBlock, editor, ol);
      placeCaretInsideEmptyBlock(li);
      actions.notifyChanged();
      return true;
    }

    if (before === '```') {
      e.preventDefault();
      const { pre: newPre, textNode } = createCodeBlockElement('');
      replaceBlock(targetBlock, editor, newPre);
      setCaret(textNode, 0);
      actions.notifyChanged();
      return true;
    }
  }

  // 6. Block triggers on Enter: ```lang (code block) and --- / *** (divider)
  if (e.key === 'Enter' && !e.shiftKey && inPlainParagraph && !mod && !e.altKey) {
    const fullText = (targetBlock.textContent ?? '').replace(/\u200B/g, '').trim();

    const fenceMatch = /^```([a-zA-Z0-9_+-]*)$/.exec(fullText);
    if (fenceMatch) {
      e.preventDefault();
      const { pre: newPre, textNode } = createCodeBlockElement(fenceMatch[1] ?? '');
      replaceBlock(targetBlock, editor, newPre);
      setCaret(textNode, 0);
      actions.notifyChanged();
      return true;
    }

    if (fullText === '---' || fullText === '***' || fullText === '___') {
      e.preventDefault();
      const hr = document.createElement('hr');
      const p = document.createElement('p');
      p.appendChild(document.createElement('br'));
      if (targetBlock === editor) {
        editor.appendChild(hr);
        editor.appendChild(p);
      } else {
        targetBlock.replaceWith(hr);
        hr.insertAdjacentElement('afterend', p);
      }
      setCaret(p, 0);
      actions.notifyChanged();
      return true;
    }
  }

  return false;
}

interface InlineRule {
  pattern: RegExp;
  tag: 'code' | 'strong' | 'em' | 'del';
  prefixGroup?: number;
  textGroup: number;
}

const INLINE_RULES: InlineRule[] = [
  { pattern: /`([^`\n]+)`$/, tag: 'code', textGroup: 1 },
  { pattern: /\*\*([^*\n]+)\*\*$/, tag: 'strong', textGroup: 1 },
  { pattern: /(^|[^*])\*([^*\n]+)\*$/, tag: 'em', prefixGroup: 1, textGroup: 2 },
  { pattern: /~~([^~\n]+)~~$/, tag: 'del', textGroup: 1 },
];

/**
 * Converts completed inline Markdown patterns (`code`, **bold**, *italic*, ~~strike~~)
 * as the user types the closing delimiter. Returns `true` if a conversion occurred.
 */
export function applyInlineMarkdownRules(editor: HTMLElement): boolean {
  const info = getSelectionInEditor(editor);
  if (!info || !info.range.collapsed) return false;
  const { range } = info;
  if (range.startContainer.nodeType !== Node.TEXT_NODE) return false;

  const textNode = range.startContainer as Text;
  const parentEl = textNode.parentElement;
  if (parentEl && (parentEl.closest('pre') || parentEl.closest('code'))) {
    return false;
  }

  const offset = range.startOffset;
  const full = textNode.nodeValue ?? '';
  const before = full.slice(0, offset);
  const after = full.slice(offset);

  for (const rule of INLINE_RULES) {
    const match = rule.pattern.exec(before);
    if (!match) continue;
    const innerText = match[rule.textGroup];
    if (!innerText || !innerText.trim()) continue;

    const keepPrefix = rule.prefixGroup ? (match[rule.prefixGroup] ?? '') : '';
    const matchStart = match.index + keepPrefix.length;
    const leadingText = before.slice(0, matchStart);

    const formatted = document.createElement(rule.tag);
    formatted.textContent = innerText;

    const parent = textNode.parentNode;
    if (!parent) return false;

    if (leadingText) {
      parent.insertBefore(document.createTextNode(leadingText), textNode);
    }
    parent.insertBefore(formatted, textNode);

    // Anchor caret outside the newly formatted inline element so continued typing exits cleanly.
    const trailing = document.createTextNode(after ? after : '\u200B');
    parent.insertBefore(trailing, textNode);
    parent.removeChild(textNode);

    setCaret(trailing, after ? 0 : 1);
    return true;
  }

  return false;
}
