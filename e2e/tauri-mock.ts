/**
 * 在浏览器预览环境注入 Tauri IPC mock，使 UI e2e 能驱动真实交互流程。
 * 通过 addInitScript 在页面脚本执行前安装。
 */
export const TAURI_MOCK = `
(() => {
  const calls = [];
  const state = {
    selectFiles: [],
    clipboardPaths: [],
    cropOutput: null,
    savePath: null,
    folder: null,
    pageSizes: [{ width: 595, height: 842, rotation: 0 }, { width: 595, height: 842, rotation: 0 }],
    rendered: { path: '/mock/page.jpg', width: 800, height: 1131, cached: false },
    // 新增：可控闸门（命中命令时挂起，直到 _release 调用）
    block: [],
    _release: null,
    // 新增：失败注入 { cmd: errorMessage }
    fail: {},
    // 新增：文件签名 { [path]: { mtime, size } }；path 不存在则抛错
    signatures: {},
    // 新增：word2pdf 结果
    word2pdfResult: { converted: ['/tmp/out/report.pdf'], skipped: [] },
    // 新增：任务命令输出路径映射
    outputs: {},
  };

  function record(cmd, args) {
    calls.push({ cmd, payload: args && 'payload' in args ? args.payload : args });
    window.__E2E_CALLS__ = calls;
  }

  async function invoke(cmd, args) {
    record(cmd, args);

    // 失败注入
    if (state.fail[cmd]) {
      throw new Error(state.fail[cmd]);
    }

    // 可控闸门：用于稳定断言"执行中/排队中"
    if (state.block && state.block.includes(cmd)) {
      await new Promise((resolve) => { state._release = resolve; });
    }

    const payload = args && 'payload' in args ? args.payload : args;
    switch (cmd) {
      case 'paste_clipboard':
        return state.clipboardPaths || [];
      case 'default_crop_output':
        return state.cropOutput || null;
      case 'select_files': {
        const file = state.selectFiles.shift();
        return file ? [file] : [];
      }
      case 'select_save_file':
        return state.savePath;
      case 'select_folder':
        return state.folder;
      case 'pdf_print_page_sizes':
        return state.pageSizes;
      case 'pdf_print_render_page':
        return state.rendered;
      case 'pdf_print_list_printers':
        return ['Mock Printer'];
      case 'pdf_print':
        return {
          printed_pages: 1,
          printer: null,
          silent: false,
          hint: null,
        };
      case 'file_signature': {
        const p = (args && args.path) || '';
        const sig = state.signatures[p];
        if (!sig) throw new Error('not found: ' + p);
        return sig;
      }
      case 'stage_compose_file':
        return '/tmp/mock-staged-' + (payload?.slot || 'doc') + '.pdf';
      case 'ensure_compose_doc':
        return '/tmp/mock-blank-' + (args.slot || 'doc') + '.pdf';
      case 'cleanup_compose_session':
        return null;
      case 'pdf_compose_save':
        return { written: [], backups: [] };
      case 'preview_operation':
        return {
          items: [
            { label: '合并结果 · 第 1 页', path: '/tmp/mock-preview-1.jpg', width: 800, height: 1131 },
            { label: '合并结果 · 第 2 页', path: '/tmp/mock-preview-2.jpg', width: 800, height: 1131 },
          ],
          outputs: ['/tmp/mock-preview.pdf'],
        };
      case 'word2pdf':
        return state.word2pdfResult;
      // Word/Markdown 双栏编辑器：文本级转换用简单可预测的实现
      case 'md_text_to_html': {
        const md = String(payload?.markdown ?? '');
        return '<p>' + md
          .replace(/&/g, '&amp;')
          .replace(/</g, '&lt;')
          .replace(/>/g, '&gt;')
          .replace(/\\n/g, '<br>') + '</p>';
      }
      case 'html_text_to_md': {
        const html = String(payload?.html ?? '');
        return html
          .replace(/<br\\s*\\/?>/gi, '\\n')
          .replace(/<[^>]+>/g, '')
          .replace(/&lt;/g, '<')
          .replace(/&gt;/g, '>')
          .replace(/&amp;/g, '&');
      }
      case 'docx_to_html':
        return '<h1>导入的 Word</h1><p>正文</p>';
      case 'docx_to_md':
        return '# 导入的 Word\\n\\n正文';
      case 'md_text_to_docx':
        return payload?.output ?? '/tmp/mock.docx';
      case 'write_text_file':
        return null;
      // 任务执行命令：统一返回字符串输出路径（App.vue outputOf 只认字符串或 payload.output）
      case 'pdf2image':
      case 'image2pdf':
      case 'pdf_merge':
      case 'pdf_split':
      case 'image_merge':
      case 'image_crop':
      case 'md2docx':
      case 'md2pdf':
      case 'add_path':
      case 'remove_path':
        return state.outputs[cmd] || ('/tmp/mock-' + cmd + '-out.' + (cmd === 'pdf2image' || cmd === 'image_merge' || cmd === 'image_crop' ? 'png' : 'pdf'));
      // 系统类
      case 'schedule_load':
        return { enabled: false, workdays_only: false, items: [] };
      case 'schedule_save':
        return null;
      case 'schedule_test':
        return null;
      case 'query_processes':
        return [];
      case 'kill_processes':
        return null;
      // 请假
      case 'leave_load':
        return { hoursPerDay: 8, records: [] };
      case 'leave_parse_records':
        return [];
      case 'leave_save':
        return null;
      // 网络分流
      case 'net_split_adapters':
        return [];
      case 'net_split_check':
      case 'net_split_status':
        return { connected: false };
      case 'net_split_apply':
      case 'net_split_restore':
      case 'net_split_set_static_ip':
      case 'net_split_audit':
        return null;
      case 'dnd_log':
      case 'start_drag':
      case 'reset_cancel':
      case 'cancel_task':
        return null;
      default:
        return null;
    }
  }

  // Tauri v2 JS API 需要的完整 internals（listen 事件系统用 transformCallback）
  let callbackId = 0;
  const callbacks = new Map();
  const listeners = new Map();

  function emitEvent(event, payload) {
    const ids = listeners.get(event) || [];
    for (const id of ids) {
      const cb = callbacks.get(id);
      if (cb) cb({ event, payload, id });
    }
  }

  window.__TAURI_INTERNALS__ = {
    invoke,
    convertFileSrc: (path) => 'asset://localhost/' + encodeURIComponent(path),
    transformCallback: (callback, once) => {
      const id = ++callbackId;
      const wrapped = (payload) => callback?.(payload);
      callbacks.set(id, once ? (p) => { callbacks.delete(id); wrapped(p); } : wrapped);
      return id;
    },
    unregisterCallback: (id) => callbacks.delete(id),
    // window / event 相关 API
    getCurrentWindow: () => ({
      listen: async () => () => {},
      onDragDropEvent: async () => () => {},
      startDragging: async () => null,
    }),
  };

  // 插件层：事件监听（进度）/ dialog / opener
  // @tauri-apps/api 的 listen() 会调用 plugin:event|listen
  const pluginInvoke = async (cmd, args) => {
    if (cmd === 'plugin:event|listen') {
      const event = args && args.event;
      const handlerId = args && args.handler;
      if (event && handlerId != null) {
        if (!listeners.has(event)) listeners.set(event, []);
        listeners.get(event).push(handlerId);
      }
      return handlerId;
    }
    if (cmd === 'plugin:event|unlisten') {
      const id = args && args.eventId;
      if (id != null) {
        for (const ids of listeners.values()) {
          const at = ids.indexOf(id);
          if (at >= 0) ids.splice(at, 1);
        }
      }
      return null;
    }
    if (cmd === 'plugin:dialog|open') return state.selectFiles.shift() || null;
    if (cmd === 'plugin:dialog|save') return state.savePath;
    if (cmd === 'plugin:opener|reveal_item_in_dir') return null;
    return null;
  };
  // 让 @tauri-apps/api/core.invoke 也走插件路由（其内部按命令前缀分发）
  window.__TAURI_INTERNALS__.invoke = (cmd, args) =>
    cmd.startsWith('plugin:') ? pluginInvoke(cmd, args) : invoke(cmd, args);

  // 暴露给测试的事件发射钩子
  window.__E2E_EMIT__ = emitEvent;
  window.__E2E_CALLS__ = calls;
  window.__E2E_STATE__ = state;
})();
`;
