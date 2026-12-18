export interface WordClipboardContent {
  html: string;
  text: string;
}

const BASE_STYLE =
  "font-family: Calibri, 'Segoe UI', 'Helvetica Neue', Arial, sans-serif; font-size: 11pt; line-height: 1.65; color: #1f2328;";

const ELEMENT_STYLES: Record<string, string> = {
  h1: "font-size: 20pt; line-height: 1.3; font-weight: bold; margin: 0 0 10pt;",
  h2: "font-size: 16pt; line-height: 1.35; font-weight: bold; margin: 16pt 0 8pt;",
  h3: "font-size: 13pt; line-height: 1.4; font-weight: bold; margin: 12pt 0 6pt;",
  h4: "font-size: 12pt; font-weight: bold; margin: 10pt 0 5pt;",
  h5: "font-size: 11pt; font-weight: bold; margin: 9pt 0 4pt;",
  h6: "font-size: 11pt; font-weight: bold; color: #57606a; margin: 9pt 0 4pt;",
  p: "margin: 0 0 8pt;",
  ul: "margin: 0 0 8pt; padding-left: 24pt;",
  ol: "margin: 0 0 8pt; padding-left: 24pt;",
  li: "margin: 0 0 2pt;",
  blockquote:
    "margin: 0 0 8pt; padding: 3pt 10pt; border-left: 2.25pt solid #d0d7de; color: #57606a;",
  code: "font-family: Consolas, 'Courier New', monospace; font-size: 10pt; background-color: #f0f1f3; padding: 0 2pt;",
  pre: "margin: 0 0 8pt; padding: 8pt 10pt; background-color: #f6f8fa; font-family: Consolas, 'Courier New', monospace; font-size: 10pt;",
  table: "border-collapse: collapse; margin: 0 0 8pt;",
  th: "border: 1pt solid #d0d7de; padding: 3pt 8pt; font-weight: bold; text-align: left;",
  td: "border: 1pt solid #d0d7de; padding: 3pt 8pt;",
  img: "max-width: 100%;",
  a: "color: #0969da; text-decoration: underline;",
  strong: "font-weight: bold;",
  b: "font-weight: bold;",
  em: "font-style: italic;",
  i: "font-style: italic;",
};

const PRE_CODE_STYLE =
  "font-family: Consolas, 'Courier New', monospace; font-size: 10pt; background-color: transparent; padding: 0;";

function applyInlineStyles(container: HTMLElement) {
  for (const element of container.querySelectorAll<HTMLElement>("*")) {
    const tag = element.tagName.toLowerCase();
    const style =
      tag === "code" && element.parentElement?.tagName === "PRE"
        ? PRE_CODE_STYLE
        : ELEMENT_STYLES[tag];
    if (style) element.setAttribute("style", style);
  }
}

const BLOCK_TAGS = new Set([
  "h1",
  "h2",
  "h3",
  "h4",
  "h5",
  "h6",
  "p",
  "ul",
  "ol",
  "li",
  "blockquote",
  "pre",
  "table",
  "div",
]);

function contextChain(el: HTMLElement, node: Node): HTMLElement[] {
  const chain: HTMLElement[] = [];
  let current = node instanceof HTMLElement ? node : node.parentElement;
  while (current && current !== el) {
    chain.unshift(current);
    current = current.parentElement;
  }
  return chain;
}

function hasBlockChild(fragment: DocumentFragment): boolean {
  return Array.from(fragment.children).some((child) =>
    BLOCK_TAGS.has(child.tagName.toLowerCase()),
  );
}

export function fragmentClipboard(
  fragment: DocumentFragment,
  text: string,
): WordClipboardContent {
  const container = document.createElement("div");
  container.setAttribute("style", BASE_STYLE);
  container.appendChild(fragment);
  applyInlineStyles(container);
  return { html: container.outerHTML, text };
}

/**
 * 复制选区。仅选中块内文字时 `cloneContents` 不会带出外层块标签，
 * 这里按选区祖先链补回块级与行内标签，保证粘贴到 Word 时仍有样式。
 */
export function selectionClipboard(
  el: HTMLElement,
  range: Range,
): WordClipboardContent {
  const fragment = range.cloneContents();
  let content: Node = fragment;
  if (!hasBlockChild(fragment)) {
    const chain = contextChain(el, range.commonAncestorContainer);
    let blockIndex = -1;
    for (let index = chain.length - 1; index >= 0; index -= 1) {
      if (BLOCK_TAGS.has(chain[index].tagName.toLowerCase())) {
        blockIndex = index;
        break;
      }
    }
    for (let index = blockIndex + 1; index < chain.length; index += 1) {
      const wrapper = document.createElement(
        chain[index].tagName.toLowerCase(),
      );
      wrapper.appendChild(content);
      content = wrapper;
    }
    if (blockIndex >= 0) {
      const block = document.createElement(
        chain[blockIndex].tagName.toLowerCase(),
      );
      block.appendChild(content);
      content = block;
    }
  }
  const container = document.createElement("div");
  container.setAttribute("style", BASE_STYLE);
  container.appendChild(content);
  applyInlineStyles(container);
  return { html: container.outerHTML, text: range.toString() };
}

export function wholeWordClipboard(el: HTMLElement): WordClipboardContent {
  const range = document.createRange();
  range.selectNodeContents(el);
  return fragmentClipboard(range.cloneContents(), el.innerText);
}
