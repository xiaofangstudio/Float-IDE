import React, { useCallback, useEffect, useRef, useState } from 'react';
import { api, type McpStatus } from '../core/tauri';
import { IconPlay, IconStop } from '../ui/icons';
import { loadSettings, saveSettings, SETTINGS_EVENT, type Settings } from '../ui/settings';

/* MCP 面板：把 Float IDE 变成一个 MCP 服务器，外部 AI 客户端可以借此
 * 读工程、搜代码、跑脚本、拿诊断。
 *
 * 默认只绑 127.0.0.1，不对外监听；配置里给的一串 JSON 直接贴到客户端即可。 */

type Props = {
  projectDir: string;
  onClose: () => void;
  /** 作为整页标签打开时为 true */
  embedded?: boolean;
};

const DEFAULT_PORT = 17871;

const TOOL_DOC: { name: string; desc: string }[] = [
  { name: 'project_info', desc: '当前工程名称与根路径' },
  { name: 'list_files', desc: '递归列出工程文件（可筛后缀）' },
  { name: 'read_file', desc: '读工程内文件' },
  { name: 'write_file', desc: '原子写入工程文件' },
  { name: 'search', desc: '全文搜索，返回文件/行号/该行内容' },
  { name: 'run_script', desc: '跑一段代码；传 path 就跑整个工程主文件（含 import），返回输出与带行号的报错' },
  { name: 'run', desc: '一键运行：可选 VM / AOT，inputs 直接喂给 ask，timeoutMs 控制超时（VM 置停止标记，AOT 杀进程）' },
  { name: 'stop', desc: '停止正在跑的任务：VM 停止标记 + 杀掉 MCP 起的 AOT 子进程' },
  { name: 'test', desc: '一键测试：跑 tests/ 或 test_*.co、*_test.co（每个 30s 超时），返回通过/失败与每个文件的报错' },
  { name: 'check', desc: '一键查 bug：单文件或全工程扫语法/语义诊断' },
  { name: 'docs_list', desc: 'Copper 教程目录（新语言，AI 先看这个）' },
  { name: 'docs_get', desc: '读某一章教程：讲解 + 示例 + 输出 + 注意点' },
  { name: 'docs_search', desc: '在教程里搜关键字，返回章节与小节片段' },
  { name: 'env_info', desc: 'Copper 环境是否就绪、编译器路径、文档位置' },
  { name: 'get_diagnostics', desc: '对 Copper 源文件做语法与语义检查（会摊平 import，跨文件不误报）' },
  { name: 'get_outline', desc: '返回文件的符号大纲' }
];

export function McpPanel({ projectDir, onClose, embedded }: Props) {
  const [status, setStatus] = useState<McpStatus | null>(null);
  const [port, setPort] = useState(DEFAULT_PORT);
  const [log, setLog] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState('');
  const [copied, setCopied] = useState(false);
  const logRef = useRef<HTMLDivElement>(null);
  /* AI 前台演示开关：存在设置里，跨重启保持 */
  const [stageOn, setStageOn] = useState<boolean>(() => loadSettings().aiStage);
  useEffect(() => {
    const onSettings = (e: Event): void => {
      const s = (e as CustomEvent<Settings>).detail;
      if (s) setStageOn(s.aiStage);
    };
    window.addEventListener(SETTINGS_EVENT, onSettings);
    return () => window.removeEventListener(SETTINGS_EVENT, onSettings);
  }, []);
  const toggleStage = (): void => {
    const next = { ...loadSettings(), aiStage: !stageOn };
    saveSettings(next);
    setStageOn(next.aiStage);
  };
  /* 演示一次：不写任何文件，只发一条假事件让界面走完整套动画，验证演示链路 */
  const demoOnce = (): void => {
    window.dispatchEvent(new CustomEvent('float:ai-demo', { detail: 'main.co' }));
  };

  const refresh = useCallback(async (): Promise<void> => {
    try {
      const st = await api.mcpStatus();
      setStatus(st);
      if (st.port) setPort(st.port);
      setLog(await api.mcpLog());
    } catch {
      setStatus(null);
    }
  }, []);

  useEffect(() => {
    void refresh();
    const t = window.setInterval(() => { void refresh(); }, 2000);
    return () => window.clearInterval(t);
  }, [refresh]);

  useEffect(() => {
    const el = logRef.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [log.length]);

  const start = async (): Promise<void> => {
    setBusy(true);
    setMsg('');
    try {
      const st = await api.mcpStart(port, projectDir);
      setStatus(st);
      setLog(await api.mcpLog());
    } catch (e) {
      setMsg(String(e).replace(/^Error:\s*/, ''));
    } finally {
      setBusy(false);
    }
  };

  const stop = async (): Promise<void> => {
    setBusy(true);
    try {
      await api.mcpStop();
      await refresh();
    } finally {
      setBusy(false);
    }
  };

  const running = !!status?.running;
  const url = `http://127.0.0.1:${status?.port || port}/mcp`;

  const configJson = JSON.stringify({
    mcpServers: {
      'float-ide': {
        type: 'http',
        url
      }
    }
  }, null, 2);

  const copy = async (): Promise<void> => {
    try {
      await navigator.clipboard.writeText(configJson);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1800);
    } catch { /* 忽略 */ }
  };

  return (
    <div className={`mcp-panel ${embedded ? 'embedded' : ''}`}>
      <div className="mcp-head">
        <span className={`mcp-dot ${running ? 'on' : ''}`} />
        <span className="mcp-title">MCP 服务器</span>
        <span className="mcp-state">{running ? '运行中' : '已停止'}</span>
        <span className="tool-grow" />
        {running
          ? <button className="pp-btn danger" disabled={busy} onClick={() => void stop()}><IconStop size={11} /> 停止</button>
          : <button className="pp-btn primary" disabled={busy} onClick={() => void start()}><IconPlay size={11} /> 启动</button>}
        {!embedded && <button className="pp-x" onClick={onClose}>✕</button>}
      </div>

      {!running && (
        <div className="mcp-row">
          <label>端口</label>
          <input
            type="number"
            value={port}
            min={1024}
            max={65535}
            onChange={(e) => setPort(Number(e.target.value) || DEFAULT_PORT)}
          />
          <span className="mcp-hint">只监听 127.0.0.1，外部网络访问不到</span>
        </div>
      )}

      {msg && <div className="mcp-err">{msg}</div>}

      {/* AI 前台演示：像 Tempus 那样，AI 改东西时有真鼠标点、改完给红绿加减 */}
      <div className="mcp-sect">
        <div className="mcp-sect-title">AI 前台演示</div>
        <div className="mcp-stage-row">
          <div className="mcp-stage-text">
            <b>把 AI 的改动演给你看</b>
            <span>
              外部 AI 通过 MCP 写文件时，界面会画一只鼠标飞过去点一下，被改的行闪绿、
              删掉的行闪红，右下角滚实时清单。AI 一停下来，卡片马上收掉，
              这一轮的「+N / −M」落到控制台一行。只影响画面，不影响 AI 真正写入的速度。
            </span>
          </div>
          <button
            className={`sw ${stageOn ? 'on' : ''}`}
            role="switch"
            aria-checked={stageOn}
            title={stageOn ? '点击关闭演示' : '点击开启演示'}
            onClick={toggleStage}
          >
            <span className="sw-knob" />
          </button>
        </div>
        <div className="mcp-stage-actions">
          <button className="pp-btn" onClick={demoOnce}>演示一次</button>
          <span className="mcp-hint">不改任何文件，只走一遍动画</span>
        </div>
      </div>

      <div className="mcp-row">
        <label>地址</label>
        <code className="mcp-url">{url}</code>
      </div>

      <div className="mcp-sect">
        <div className="mcp-sect-title">客户端配置（复制后贴到 Claude Desktop / Cursor / 任意 MCP 客户端）</div>
        <pre className="mcp-code">{configJson}</pre>
        <button className="pp-btn" onClick={() => void copy()}>{copied ? '已复制' : '复制配置'}</button>
      </div>

      <div className="mcp-sect">
        <div className="mcp-sect-title">对外提供的工具（{TOOL_DOC.length} 个）</div>
        <div className="mcp-tools">
          {TOOL_DOC.map((t) => (
            <div key={t.name} className="mcp-tool">
              <code>{t.name}</code>
              <span>{t.desc}</span>
            </div>
          ))}
        </div>
      </div>

      <div className="mcp-sect grow">
        <div className="mcp-sect-title">请求日志</div>
        <div className="mcp-log" ref={logRef}>
          {log.length === 0 && <div className="mcp-empty">启动后这里会显示外部客户端发来的每一次调用</div>}
          {log.map((l, i) => <div key={i} className="mcp-log-line">{l}</div>)}
        </div>
      </div>
    </div>
  );
}
