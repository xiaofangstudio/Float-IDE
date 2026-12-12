import React, { useCallback, useEffect, useRef, useState } from 'react';
import type { EditorHandle } from './EditorPane';

/* 全局右键菜单：把网页原生那套（浏览器自带的"另存为/检查"菜单）挡掉，
 * 换成 Float 自己的菜单——文字操作走编辑器 / 输入框，工程操作走 F5 那套命令。 */

type Props = {
  bus: React.MutableRefObject<{ editor?: EditorHandle }>;
  onRun: () => void;
  onCheck: () => void;
  onFind: () => void;
  onSettings: () => void;
  onMcp: () => void;
  /** 控制台/图片预览这类只读区域也给一条"清空/复制路径"？暂时用不到，保留扩展口 */
  onExtra?: (target: HTMLElement) => { label: string; run: () => void; danger?: boolean }[];
};

type Spot = { x: number; y: number; monaco: boolean; input: boolean; hasText: boolean };

const isInput = (el: HTMLElement | null): boolean => {
  if (!el) return false;
  const tag = el.tagName;
  return tag === 'INPUT' || tag === 'TEXTAREA' || el.isContentEditable;
};

export function AppMenu({ bus, onRun, onCheck, onFind, onSettings, onMcp, onExtra }: Props) {
  const [spot, setSpot] = useState<Spot | null>(null);
  const menuRef = useRef<HTMLDivElement | null>(null);

  const close = useCallback((): void => setSpot(null), []);

  useEffect(() => {
    const onCtx = (e: MouseEvent): void => {
      /* 资源管理器自己弹了自己的菜单（它已经 preventDefault），这里让位 */
      if (e.defaultPrevented) { setSpot(null); return; }
      e.preventDefault();
      const el = e.target as HTMLElement | null;
      const monaco = !!el?.closest('.monaco-editor');
      const input = isInput(el);
      const sel = window.getSelection()?.toString() ?? '';
      const hasText = sel.length > 0 || monaco || input;
      setSpot({ x: e.clientX, y: e.clientY, monaco, input, hasText });
    };
    const onDown = (e: MouseEvent): void => {
      if (menuRef.current && e.target instanceof Node && menuRef.current.contains(e.target)) return;
      setSpot(null);
    };
    const onKey = (e: KeyboardEvent): void => { if (e.key === 'Escape') setSpot(null); };
    window.addEventListener('contextmenu', onCtx);
    window.addEventListener('mousedown', onDown, true);
    window.addEventListener('blur', close);
    window.addEventListener('resize', close);
    window.addEventListener('keydown', onKey);
    return () => {
      window.removeEventListener('contextmenu', onCtx);
      window.removeEventListener('mousedown', onDown, true);
      window.removeEventListener('blur', close);
      window.removeEventListener('resize', close);
      window.removeEventListener('keydown', onKey);
    };
  }, [close]);

  /** 位置别顶出屏幕：右边/下边留白不够就往回收 */
  const style = spot ? ((): React.CSSProperties => {
    const w = 196;
    const h = 268;
    const x = Math.min(spot.x, Math.max(8, window.innerWidth - w - 8));
    const y = Math.min(spot.y, Math.max(8, window.innerHeight - h - 8));
    return { left: x, top: y, minWidth: w };
  })() : undefined;

  const ed = (): EditorHandle | undefined => bus.current.editor;

  const undo = (): void => {
    if (spot?.monaco) ed()?.runAction('undo');
    else document.execCommand('undo');
    close();
  };
  const redo = (): void => {
    if (spot?.monaco) ed()?.runAction('redo');
    else document.execCommand('redo');
    close();
  };
  const cut = (): void => {
    if (spot?.monaco) ed()?.runAction('editor.action.clipboardCutAction');
    else document.execCommand('cut');
    close();
  };
  const copy = (): void => {
    if (spot?.monaco) { ed()?.runAction('editor.action.clipboardCopyAction'); close(); return; }
    const sel = window.getSelection()?.toString() ?? '';
    if (sel) void navigator.clipboard.writeText(sel).catch(() => document.execCommand('copy'));
    else document.execCommand('copy');
    close();
  };
  const paste = async (): Promise<void> => {
    close();
    let text = '';
    try { text = await navigator.clipboard.readText(); } catch { text = ''; }
    if (!text) return;
    if (spot?.monaco) ed()?.insertAtCursor(text);
    else if (isInput(document.activeElement as HTMLElement | null)) document.execCommand('insertText', false, text);
    else ed()?.insertAtCursor(text);
  };
  const selectAll = (): void => {
    if (spot?.monaco) ed()?.runAction('editor.action.selectAll');
    else {
      const el = document.activeElement as HTMLInputElement | HTMLTextAreaElement | null;
      if (el && isInput(el)) el.select();
      else window.getSelection()?.selectAllChildren(document.body);
    }
    close();
  };

  const extra = spot ? (onExtra?.(document.body) ?? []) : [];

  return spot ? (
    <div className="ctx-menu app-ctx" ref={menuRef} style={style} onContextMenu={(e) => e.preventDefault()}>
      {spot.hasText && (
        <>
          <div className="ctx-item" onClick={undo}>撤销<span className="ctx-key">Ctrl+Z</span></div>
          <div className="ctx-item" onClick={redo}>重做<span className="ctx-key">Ctrl+Y</span></div>
          <div className="ctx-sep" />
          <div className="ctx-item" onClick={cut}>剪切<span className="ctx-key">Ctrl+X</span></div>
          <div className="ctx-item" onClick={copy}>复制<span className="ctx-key">Ctrl+C</span></div>
          <div className="ctx-item" onClick={() => void paste()}>粘贴<span className="ctx-key">Ctrl+V</span></div>
          <div className="ctx-item" onClick={selectAll}>全选<span className="ctx-key">Ctrl+A</span></div>
          <div className="ctx-sep" />
        </>
      )}
      <div className="ctx-item" onClick={() => { close(); onRun(); }}>运行<span className="ctx-key">F5</span></div>
      <div className="ctx-item" onClick={() => { close(); onCheck(); }}>检查语法<span className="ctx-key">Ctrl+B</span></div>
      <div className="ctx-item" onClick={() => { close(); onFind(); }}>在文件中查找<span className="ctx-key">Ctrl+Shift+F</span></div>
      {extra.map((it) => (
        <div key={it.label} className={`ctx-item ${it.danger ? 'danger' : ''}`} onClick={() => { close(); it.run(); }}>{it.label}</div>
      ))}
      <div className="ctx-sep" />
      <div className="ctx-item" onClick={() => { close(); onSettings(); }}>偏好设置…</div>
      <div className="ctx-item" onClick={() => { close(); onMcp(); }}>MCP 服务器…</div>
    </div>
  ) : null;
}
