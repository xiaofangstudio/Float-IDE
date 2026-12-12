import React, { useCallback, useEffect, useRef, useState } from 'react';
import { loadSettings, SETTINGS_EVENT, type Settings } from '../ui/settings';

/* AI 前台演示（像 Tempus 那样）：
 * 外部 AI 通过 MCP 改工程时，屏幕上真的有一只鼠标飞过去、点一下、目标行闪绿/闪红，
 * 右下角同时滚动一条实况（改了哪个文件、+几行 −几行），全部收工后给一次总结算。
 *
 * 数据来源：Rust 侧 mcp.rs 每次写盘 emit 的 `ai:op`。
 * 这里只负责「演」，不碰文件，所以出错也不会影响 AI 的实际写入。 */

export type AiOp = {
  op: string;
  path: string;
  added?: number[];
  removed?: number[];
  addedCount?: number;
  removedCount?: number;
  note?: string;
  ts?: number;
};

type Props = {
  projectDir: string;
  /** 让编辑器把改过的行标出来 */
  flash: (relPath: string, added: number[], removed: number[]) => void;
  /** 把某个文件在编辑器里打开（让用户真看到内容在变） */
  openFile: (absPath: string) => void;
};

const sleep = (ms: number) => new Promise<void>((r) => window.setTimeout(r, ms));

const OP_TEXT: Record<string, string> = {
  write_file: '改写',
  create_file: '新建',
  delete_file: '删除',
  rename_file: '重命名',
  run: '运行'
};

/** 元素中心点（找不到就给 null，宁可不画也不乱画） */
function centerOf(el: Element | null): { x: number; y: number } | null {
  if (!el) return null;
  const r = el.getBoundingClientRect();
  if (r.width < 2 || r.height < 2) return null;
  return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
}

export function AiStage({ projectDir, flash, openFile }: Props) {
  const [enabled, setEnabled] = useState<boolean>(() => loadSettings().aiStage);
  useEffect(() => {
    const onSettings = (e: Event): void => {
      const s = (e as CustomEvent<Settings>).detail;
      if (s) setEnabled(s.aiStage);
    };
    window.addEventListener(SETTINGS_EVENT, onSettings);
    return () => window.removeEventListener(SETTINGS_EVENT, onSettings);
  }, []);
  const [pos, setPos] = useState({ x: -200, y: -200 });
  const [visible, setVisible] = useState(false);
  const [clicking, setClicking] = useState<{ x: number; y: number; n: number } | null>(null);
  const [log, setLog] = useState<AiOp[]>([]);
  const [pressed, setPressed] = useState(false);

  const queue = useRef<AiOp[]>([]);
  const running = useRef(false);
  const idleTimer = useRef<number | undefined>(undefined);
  const totalAdd = useRef(0);
  const totalDel = useRef(0);
  const files = useRef<Set<string>>(new Set());
  const enabledRef = useRef(enabled);
  enabledRef.current = enabled;

  const abs = useCallback((rel: string): string => {
    if (/^[A-Za-z]:[\\/]/.test(rel) || rel.startsWith('/')) return rel.replace(/\\/g, '/');
    return projectDir.replace(/\\/g, '/').replace(/\/+$/, '') + '/' + rel.replace(/^\/+/, '');
  }, [projectDir]);

  /** 一条 op 的完整表演：飞到文件行 → 点一下 → 开文件 → 标行 */
  const perform = useCallback(async (op: AiOp): Promise<void> => {
    if (!enabledRef.current) return;
    const rel = op.path.split(' → ')[0];
    const absPath = abs(rel);
    setVisible(true);

    // 1) 资源管理器里找这个文件（有就飞过去点一下，没有就飞到编辑器中间）
    const row = document.querySelector(`.tree-item[data-path="${CSS.escape(absPath)}"]`);
    const hit = centerOf(row);
    const editorHit = centerOf(document.querySelector('.editor-host'));
    const fallback = { x: window.innerWidth * 0.55, y: window.innerHeight * 0.45 };
    const first = hit ?? fallback;
    setPos(first);
    await sleep(360);

    if (hit) {
      setPressed(true);
      setClicking({ x: hit.x, y: hit.y, n: Date.now() });
      await sleep(140);
      setPressed(false);
      await sleep(160);
    }

    // 2) 文本改动才需要开文件、标行（删除/重命名没有行号）
    const added = op.added ?? [];
    const removed = op.removed ?? [];
    if (op.op !== 'delete_file' && op.op !== 'rename_file' && (added.length || removed.length)) {
      openFile(absPath);
      flash(absPath, added, removed);
      const target = editorHit ?? fallback;
      setPos({ x: target.x, y: target.y - 60 });
      await sleep(260);
      setClicking({ x: target.x, y: target.y - 60, n: Date.now() });
      await sleep(150);
    }
    await sleep(220);
  }, [abs, flash, openFile]);

  const pump = useCallback(async (): Promise<void> => {
    if (running.current) return;
    running.current = true;
    while (queue.current.length) {
      const op = queue.current.shift()!;
      try { await perform(op); } catch { /* 演示失败不影响任何真实操作 */ }
    }
    running.current = false;
    /* 队列空了 = AI 这一会儿没在改东西：鼠标和实况卡立刻收掉，不留残影 */
    if (!queue.current.length) setVisible(false);
  }, [perform]);

  const settle = useCallback((): void => {
    const add = totalAdd.current;
    const del = totalDel.current;
    const n = files.current.size;
    totalAdd.current = 0;
    totalDel.current = 0;
    files.current = new Set();
    setLog([]);
    setVisible(false);
    if (!add && !del && !n) return;
    /* 界面上的卡立刻消失，这一轮的账直接落到控制台一行 —— 不占屏幕也不丢信息 */
    window.dispatchEvent(new CustomEvent('float:ai-done', { detail: { files: n, add, del } }));
  }, []);

  useEffect(() => {
    if (typeof window === 'undefined' || !('__TAURI_INTERNALS__' in window)) return;
    let un: (() => void) | undefined;
    let alive = true;
    void (async () => {
      try {
        const { listen } = await import('@tauri-apps/api/event');
        const off = await listen<AiOp>('ai:op', (ev) => {
          if (!alive) return;
          const op = ev.payload;
          totalAdd.current += op.addedCount ?? 0;
          totalDel.current += op.removedCount ?? 0;
          files.current.add(op.path);
          setLog((l) => [...l.slice(-5), op]);
          window.clearTimeout(idleTimer.current);
          idleTimer.current = window.setTimeout(settle, 2600);
          if (!enabledRef.current) return;
          queue.current.push(op);
          void pump();
        });
        un = off;
      } catch { /* 非 Tauri 环境（浏览器预览）就没有这套东西 */ }
    })();
    return () => { alive = false; un?.(); window.clearTimeout(idleTimer.current); };
  }, [pump, settle]);

  /* MCP 面板上的「演示一次」：不写盘，只往队列里塞一条假改动走完整套动画 */
  useEffect(() => {
    const onDemo = (e: Event): void => {
      const p = (e as CustomEvent<string>).detail || (projectDir + '/main.co');
      const op: AiOp = {
        op: 'write_file',
        path: p,
        added: [3, 4, 5],
        removed: [8],
        addedCount: 3,
        removedCount: 1,
        note: '演示'
      };
      totalAdd.current += 3;
      totalDel.current += 1;
      files.current.add(p);
      setLog((l) => [...l.slice(-5), op]);
      window.clearTimeout(idleTimer.current);
      idleTimer.current = window.setTimeout(settle, 2600);
      if (!enabledRef.current) return;
      queue.current.push(op);
      void pump();
    };
    window.addEventListener('float:ai-demo', onDemo);
    return () => window.removeEventListener('float:ai-demo', onDemo);
  }, [pump, settle, projectDir]);

  if (!enabled) return null;
  const active = visible || log.length > 0;

  return (
    <div className="aistage" aria-hidden={!active}>
      {/* 假鼠标：一个细箭头 + 悬停时的浅色光圈，点下去缩一下 */}
      <div
        className={`ai-cursor ${pressed ? 'pressed' : ''} ${active ? 'on' : ''}`}
        style={{ transform: `translate(${pos.x}px, ${pos.y}px)` }}
      >
        <svg width="22" height="22" viewBox="0 0 24 24">
          <path
            d="M5 3l14 8.2-5.9 1.5L10.6 19z"
            fill="#ffffff"
            stroke="#111827"
            strokeWidth="1.6"
            strokeLinejoin="round"
          />
        </svg>
        <span className="ai-cursor-tag">AI</span>
      </div>
      {clicking && (
        <span
          key={clicking.n}
          className="ai-ripple"
          style={{ left: clicking.x, top: clicking.y }}
        />
      )}
      {active && (
        <div className="ai-hud">
          <div className="ai-hud-title">
            <span className="ai-live-dot" />
            AI 正在改工程
          </div>
          {log.length === 0 && <div className="ai-hud-sub">等待第一条改动…</div>}
          {log.map((o, i) => (
            <div className="ai-hud-row" key={i}>
              <span className={`ai-op ${o.op}`}>{OP_TEXT[o.op] ?? o.op}</span>
              <span className="ai-path" title={o.path}>{o.path}</span>
              {(o.addedCount ?? 0) > 0 && <span className="ai-add">+{o.addedCount}</span>}
              {(o.removedCount ?? 0) > 0 && <span className="ai-del">−{o.removedCount}</span>}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
