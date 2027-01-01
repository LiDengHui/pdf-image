<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { toast } from "../utils/feedback";
import { useSessionState } from "../utils/sessionState";
import {
  selectionClipboard,
  wholeWordClipboard,
  type WordClipboardContent,
} from "../utils/wordClipboard";

type Mode = "md-word" | "word-md";
const modeOptions = [
  { label: "Markdown → Word", value: "md-word" },
  { label: "Word → Markdown", value: "word-md" },
];
type PaneFormat = "markdown" | "word";

const SAMPLE_MARKDOWN = `# 示例文档

左侧编辑 Markdown，右侧实时渲染为 Word 样式。

- 支持**加粗**、*斜体*、\`代码\`
- 公式：$E = mc^2$

| 列一 | 列二 |
| ---- | ---- |
| A    | B    |

> 两侧都可以直接修改，也可以复制。
`;

const inTauri = "__TAURI_INTERNALS__" in window;

const mode = useSessionState<Mode>("mdword.mode", "md-word");
const markdown = useSessionState("mdword.markdown", SAMPLE_MARKDOWN);
const wordHtml = useSessionState("mdword.wordHtml", "");
const wordEl = ref<HTMLElement | null>(null);
const converting = ref(false);
const saving = ref(false);
const error = ref("");

const panes = computed<{ format: PaneFormat; title: string }[]>(() => {
  const markdownPane = { format: "markdown" as const, title: "Markdown" };
  const wordPane = { format: "word" as const, title: "Word" };
  return mode.value === "md-word"
    ? [markdownPane, wordPane]
    : [wordPane, markdownPane];
});

let timer: ReturnType<typeof setTimeout> | undefined;
let pending: (() => Promise<void>) | undefined;

function schedule(task: () => Promise<void>) {
  pending = task;
  if (timer !== undefined) clearTimeout(timer);
  timer = setTimeout(() => {
    timer = undefined;
    const run = pending;
    pending = undefined;
    void run?.();
  }, 350);
}

function cancelPending() {
  if (timer !== undefined) clearTimeout(timer);
  timer = undefined;
  pending = undefined;
}

async function markdownToWord() {
  if (!inTauri) return;
  if (!markdown.value.trim()) {
    wordHtml.value = "";
    return;
  }
  converting.value = true;
  error.value = "";
  try {
    const html = await invoke<string>("md_text_to_html", {
      markdown: markdown.value,
    });
    if (document.activeElement !== wordEl.value) wordHtml.value = html;
  } catch (e) {
    error.value = String(e);
  } finally {
    converting.value = false;
  }
}

async function wordToMarkdown() {
  const el = wordEl.value;
  if (!inTauri || !el) return;
  converting.value = true;
  error.value = "";
  try {
    markdown.value = await invoke<string>("html_text_to_md", {
      html: el.innerHTML,
    });
  } catch (e) {
    error.value = String(e);
  } finally {
    converting.value = false;
  }
}

function onMarkdownInput() {
  schedule(markdownToWord);
}

let savedWordRange: Range | null = null;

function rangeWithinWord(el: HTMLElement): Range | null {
  const selection = window.getSelection();
  if (!selection || selection.rangeCount === 0 || selection.isCollapsed) {
    return null;
  }
  const range = selection.getRangeAt(0);
  if (!el.contains(range.commonAncestorContainer)) return null;
  return range;
}

function rememberWordSelection() {
  const el = wordEl.value;
  if (!el) return;
  const range = rangeWithinWord(el);
  if (range) savedWordRange = range.cloneRange();
}

function wordCopyContent(el: HTMLElement): WordClipboardContent {
  const live = rangeWithinWord(el);
  if (live) return selectionClipboard(el, live);
  if (
    savedWordRange &&
    !savedWordRange.collapsed &&
    el.contains(savedWordRange.commonAncestorContainer)
  ) {
    return selectionClipboard(el, savedWordRange);
  }
  return wholeWordClipboard(el);
}

function onWordCopy(event: ClipboardEvent) {
  const el = wordEl.value;
  if (!el) return;
  const range = rangeWithinWord(el);
  if (!range) return;
  const payload = selectionClipboard(el, range);
  event.clipboardData?.setData("text/html", payload.html);
  event.clipboardData?.setData("text/plain", payload.text);
  event.preventDefault();
}

function onWordInput() {
  savedWordRange = null;
  schedule(wordToMarkdown);
}

function setWordEl(el: unknown) {
  wordEl.value = (el as HTMLElement | null) ?? null;
}

async function copy(format: PaneFormat) {
  try {
    if (format === "markdown") {
      await navigator.clipboard.writeText(markdown.value);
    } else {
      const el = wordEl.value;
      const { html, text }: WordClipboardContent = el
        ? wordCopyContent(el)
        : { html: "", text: "" };
      if (typeof ClipboardItem !== "undefined" && navigator.clipboard.write) {
        await navigator.clipboard.write([
          new ClipboardItem({
            "text/html": new Blob([html], { type: "text/html" }),
            "text/plain": new Blob([text], { type: "text/plain" }),
          }),
        ]);
      } else {
        await navigator.clipboard.writeText(text);
      }
    }
    toast.success("已复制");
  } catch {
    toast.error("复制失败");
  }
}

async function importWord() {
  const paths = await invoke<string[]>("select_files", { filter: "docx" });
  const path = paths?.[0];
  if (!path) return;
  converting.value = true;
  error.value = "";
  try {
    const [html, md] = await Promise.all([
      invoke<string>("docx_to_html", { path }),
      invoke<string>("docx_to_md", { path }),
    ]);
    wordHtml.value = html;
    markdown.value = md;
  } catch (e) {
    error.value = String(e);
  } finally {
    converting.value = false;
  }
}

async function saveWord() {
  const path = await invoke<string | null>("select_save_file", {
    filter: "docx",
    defaultName: "document.docx",
  });
  if (!path) return;
  saving.value = true;
  error.value = "";
  try {
    await invoke("md_text_to_docx", { markdown: markdown.value, output: path });
    toast.success("已保存 Word 文档");
  } catch (e) {
    error.value = String(e);
  } finally {
    saving.value = false;
  }
}

async function saveMarkdown() {
  const path = await invoke<string | null>("select_save_file", {
    filter: "markdown",
    defaultName: "document.md",
  });
  if (!path) return;
  saving.value = true;
  error.value = "";
  try {
    await invoke("write_text_file", { path, content: markdown.value });
    toast.success("已保存 Markdown");
  } catch (e) {
    error.value = String(e);
  } finally {
    saving.value = false;
  }
}

if (inTauri && !wordHtml.value) void markdownToWord();
document.addEventListener("selectionchange", rememberWordSelection);

onBeforeUnmount(() => {
  cancelPending();
  document.removeEventListener("selectionchange", rememberWordSelection);
});
</script>

<template>
  <div class="editor-view">
    <div class="editor-toolbar form-card">
      <GlassSegmented v-model="mode" :options="modeOptions" />
      <div class="editor-actions">
        <span v-if="converting" class="muted-text">转换中…</span>
        <span v-if="error" class="editor-error" :title="error">{{
          error
        }}</span>
        <GlassButton type="info" size="small" @click="importWord"
          >导入 Word</GlassButton
        >
        <GlassButton
          type="info"
          size="small"
          :loading="saving"
          @click="saveWord"
        >
          保存为 Word
        </GlassButton>
        <GlassButton
          type="info"
          size="small"
          :loading="saving"
          @click="saveMarkdown"
        >
          保存为 Markdown
        </GlassButton>
      </div>
    </div>

    <div v-if="!inTauri" class="muted-text editor-hint">
      浏览器预览模式下无法调用转换，请在桌面应用中使用。
    </div>

    <div class="editor-panes">
      <section
        v-for="pane in panes"
        :key="pane.format"
        class="editor-pane form-card"
      >
        <header class="pane-head">
          <span class="pane-title">{{ pane.title }}</span>
          <span class="muted-text pane-hint">
            {{
              pane.format === "word"
                ? "渲染结果，可直接编辑"
                : "源文本，可直接编辑"
            }}
          </span>
          <GlassButton
            type="info"
            class="btn-text"
            size="small"
            @click="copy(pane.format)"
          >
            复制
          </GlassButton>
        </header>
        <GlassTextarea
          v-if="pane.format === 'markdown'"
          v-model="markdown"
          class="pane-md"
          spellcheck="false"
          placeholder="在此输入 Markdown…"
          @input="onMarkdownInput"
        />
        <div
          v-else
          :ref="setWordEl"
          v-html="wordHtml"
          class="pane-word"
          contenteditable="true"
          spellcheck="false"
          @input="onWordInput"
          @copy="onWordCopy"
        />
      </section>
    </div>
  </div>
</template>

<style scoped>
.editor-view {
  display: flex;
  flex-direction: column;
  gap: 12px;
  flex: 1;
  min-height: 0;
}
.editor-toolbar {
  display: flex;
  align-items: center;
  gap: 12px;
  flex-wrap: wrap;
  padding: 10px 14px;
}
.editor-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-left: auto;
  flex-wrap: wrap;
}
.editor-error {
  max-width: 320px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--danger);
  font-size: var(--font-xs);
}
.editor-hint {
  font-size: var(--font-sm);
}
.editor-panes {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
  gap: 12px;
  flex: 1;
  min-height: 0;
}
.editor-pane {
  display: flex;
  flex-direction: column;
  min-height: 520px;
  overflow: hidden;
}
.pane-head {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 8px 12px;
  border-bottom: 1px solid var(--border-subtle);
}
.pane-title {
  font-weight: 600;
}
.pane-hint {
  margin-right: auto;
  font-size: var(--font-xs);
}
.editor-pane .pane-md.gu-textarea {
  display: flex;
  flex: 1;
  width: 100%;
  min-height: 0;
  padding: 14px 16px;
  border: none;
  border-radius: 0;
  outline: none;
  background: transparent;
  box-shadow: none;
  color: var(--text);
}
.editor-pane .pane-md.gu-textarea:hover,
.editor-pane .pane-md.gu-textarea:focus {
  border: none;
  box-shadow: none;
}
.editor-pane .pane-md :deep(.gu-textarea__inner) {
  flex: 1;
  min-height: 0;
  color: var(--text);
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 13px;
  line-height: 1.7;
  resize: none;
}
.pane-word {
  flex: 1;
  min-height: 0;
  margin: 12px;
  padding: 30px 36px;
  overflow: auto;
  background: #fff;
  color: #1f2328;
  border-radius: 6px;
  box-shadow: 0 2px 10px rgba(0, 0, 0, 0.12);
  font-family: Calibri, "Segoe UI", "Helvetica Neue", Arial, sans-serif;
  font-size: 14px;
  line-height: 1.65;
  overflow-wrap: anywhere;
  outline: none;
}
.pane-word:empty::before {
  content: "Word 预览将显示在这里";
  color: #999;
}
.pane-word:focus {
  box-shadow:
    0 0 0 2px var(--accent),
    0 2px 10px rgba(0, 0, 0, 0.12);
}
.pane-word :deep(h1) {
  font-size: 24px;
  line-height: 1.3;
  margin: 0 0 12px;
}
.pane-word :deep(h2) {
  font-size: 20px;
  line-height: 1.35;
  margin: 20px 0 10px;
}
.pane-word :deep(h3) {
  font-size: 16px;
  margin: 16px 0 8px;
}
.pane-word :deep(p) {
  margin: 0 0 10px;
}
.pane-word :deep(ul),
.pane-word :deep(ol) {
  margin: 0 0 10px;
  padding-left: 24px;
}
.pane-word :deep(blockquote) {
  margin: 0 0 10px;
  padding: 4px 12px;
  border-left: 3px solid #d0d7de;
  color: #57606a;
}
.pane-word :deep(code) {
  padding: 1px 4px;
  background: #f0f1f3;
  border-radius: 3px;
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 12.5px;
}
.pane-word :deep(pre) {
  padding: 10px 12px;
  overflow: auto;
  background: #f6f8fa;
  border-radius: 4px;
}
.pane-word :deep(table) {
  border-collapse: collapse;
  margin: 0 0 12px;
}
.pane-word :deep(th),
.pane-word :deep(td) {
  padding: 4px 10px;
  border: 1px solid #d0d7de;
}
.pane-word :deep(img) {
  max-width: 100%;
}
@media (max-width: 1100px) {
  .editor-panes {
    grid-template-columns: minmax(0, 1fr);
  }
  .editor-pane {
    min-height: 360px;
  }
}
</style>
