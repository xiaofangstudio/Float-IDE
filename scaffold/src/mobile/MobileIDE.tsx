/* Float IDE 手机版。 */

import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { mobileApi, type Bootstrap, type MFile, type MProject } from './bridge';
import { CodeEditor, type CodeEditorHandle } from './editor';

type LogKind = 'out' | 'err' | 'ask' | 'in' | 'sep' | 'dim';
type LogLine = { id: number; text: string; kind: LogKind };

const ICON = {
  play: 'M8 5.2v13.6c0 .8.9 1.3 1.6.9l11.2-6.8c.7-.4.7-1.4 0-1.8L9.6 4.3C8.9 3.9 8 4.4 8 5.2z',
  stop: 'M7 7h10v10H7z',
  folder: 'M3.5 6.5h5l2 2.2h10v9.3a1.5 1.5 0 0 1-1.5 1.5H5A1.5 1.5 0 0 1 3.5 18z',
  more: 'M6 12h.01M12 12h.01M18 12h.01',
  back: 'M15 5l-7 7 7 7',
  plus: 'M12 5v14M5 12h14',
  trash: 'M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13',
  save: 'M5 4h11l4 4v12H5zM8 4v6h7V4M8 15h8',
  check: 'M4 12.5l5 5 11-11',
  close: 'M6 6l12 12M18 6L6 18',
  file: 'M6 3h7l5 5v13H6zM13 3v5h5',
};

function Icon({ d, size = 22 }: { d: string; size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor"
      strokeWidth={1.8} strokeLinecap="round" strokeLinejoin="round">
      <path d={d} />
    </svg>
  );
}

/** 把最近几行里的「1 打恶魔 / 2 打自己」变成按钮。
 *  一行里可能并排好几个选项（`1 打恶魔   2 打自己   3 用道具`），
 *  所以标签取到「下一个 N 」之前为止，不能把整行当第一个选项的标签。 */
const SNIPPETS: { label: string; code: string }[] = [
  { label: 'if', code: 'if (${})\n    \n' },
  { label: 'else', code: 'else\n    \n' },
  { label: 'for', code: 'for i in range(${})\n    \n' },
  { label: 'while', code: 'while (${})\n    \n' },
  { label: 'func', code: 'func ${}()\n    \n' },
  { label: 'print', code: 'print("${}")' },
  { label: 'ask', code: 'ask "${}"' },
  { label: 'class', code: 'class ${}\n    \n' },
  { label: 'try', code: 'try\n    \ncatch e\n    \n' },
];

const EXAMPLES: { name: string; code: string }[] = [
  {
    name: '示例·猜数字',
    code: `print("我心里想了一个 1 到 100 的数")
int secret = 42
int tries = 0
forever
    ask "你猜是多少"
    int g = int(ans)
    tries++
    if (g == secret)
        print("猜对了，用了 {tries} 次")
        break
    if (g < secret)
        print("小了")
    else
        print("大了")
`,
  },
  {
    name: '示例·FizzBuzz',
    code: `for i in range(20)
    int n = i + 1
    if (n % 15 == 0)
        print("FizzBuzz")
    else
        if (n % 3 == 0)
            print("Fizz")
        else
            if (n % 5 == 0)
                print("Buzz")
            else
                print("{n}")
`,
  },
  {
    name: '示例·乘法表',
    code: `for i in range(9)
    int a = i + 1
    str line = ""
    for j in range(a)
        int b = j + 1
        line = "{line} {b}x{a}={a * b}"
    print(line)
`,
  },
];

function optionChips(lines: LogLine[]): { key: string; label: string }[] {
  const out: { key: string; label: string }[] = [];
  for (let i = lines.length - 1; i >= 0 && i >= lines.length - 14; i--) {
    const t = lines[i].text;
    if (lines[i].kind !== 'out' && lines[i].kind !== 'ask') continue;
    const re = /(\d+)\s+([^\n]*?)(?=\s+\d+\s+|$)/g;
    let m: RegExpExecArray | null;
    while ((m = re.exec(t))) {
      const label = m[2].trim();
      if (!label || label.length > 24) continue;
      if (!out.some((o) => o.key === m![1])) out.push({ key: m[1], label });
    }
    if (out.length) break;
  }
  return out.slice(0, 4);
}

export function MobileIDE() {
  const [boot, setBoot] = useState<Bootstrap | null>(null);
  const [project, setProject] = useState<MProject | null>(null);
  const [file, setFile] = useState<MFile | null>(null);
  const [code, setCode] = useState('');
  const [dirty, setDirty] = useState(false);
  const [lines, setLines] = useState<LogLine[]>([]);
  const [running, setRunning] = useState(false);
  const [prompt, setPrompt] = useState<{ runId: string; text: string } | null>(null);
  const [answer, setAnswer] = useState('');
  const [consoleOpen, setConsoleOpen] = useState(true);
  const [sheet, setSheet] = useState<'none' | 'projects' | 'menu' | 'new' | 'import' | 'file' | 'demo' | 'snip' | 'backup'>('none');

  /* 安卓 WebView 的 fixed 元素不会被软键盘顶起来，底部面板会整块被键盘盖住 —— 自己量键盘高度抬上去 */
  const [kb, setKb] = useState(0);
  useEffect(() => {
    const vv = window.visualViewport;
    if (!vv) return undefined;
    const sync = () => setKb(Math.max(0, Math.round(window.innerHeight - vv.height - vv.offsetTop)));
    vv.addEventListener('resize', sync);
    vv.addEventListener('scroll', sync);
    sync();
    return () => { vv.removeEventListener('resize', sync); vv.removeEventListener('scroll', sync); };
  }, []);
  const [newName, setNewName] = useState('');
  const headRef = useRef<HTMLElement | null>(null);
  useEffect(() => {
    const el = headRef.current;
    if (!el) return undefined;
    const set = () => document.documentElement.style.setProperty('--m-head-h', `${el.getBoundingClientRect().height}px`);
    set();
    const ro = new ResizeObserver(set);
    ro.observe(el);
    return () => ro.disconnect();
  }, [project]);
  const [fileMenu, setFileMenu] = useState<MFile | null>(null);
  const [fileName, setFileName] = useState('');
  const [ctx, setCtx] = useState<{ x: number; y: number } | null>(null);
  const [backups, setBackups] = useState<{ name: string; path: string; size: number; project: string }[]>([]);
  const ctxTimer = useRef<number | undefined>(undefined);
  const ctxStart = useRef<{ x: number; y: number } | null>(null);
  const [importCode, setImportCode] = useState('');
  const [font, setFont] = useState<number>(() => Number(localStorage.getItem('float.mobile.font') || 13.5));
  const [dark, setDark] = useState<boolean>(() => {
    const saved = localStorage.getItem('float.mobile.theme');
    if (saved === 'dark') return true;
    if (saved === 'light') return false;
    return typeof window !== 'undefined' && !!window.matchMedia?.('(prefers-color-scheme: dark)').matches;
  });
  const [findOpen, setFindOpen] = useState(false);
  const [findText, setFindText] = useState('');
  const [replaceText, setReplaceText] = useState('');
  const [answers, setAnswers] = useState<string[]>(() => {
    try { return JSON.parse(localStorage.getItem('float.mobile.answers') || '[]') as string[]; } catch { return []; }
  });
  const [toast, setToast] = useState('');
  const [steps, setSteps] = useState(0);

  const edRef = useRef<CodeEditorHandle | null>(null);
  const fileRef = useRef<HTMLInputElement | null>(null);
  const cursorRef = useRef<Record<string, number>>({});
  const pressTimer = useRef<number | undefined>(undefined);
  const pressedLong = useRef(false);
  const logRef = useRef<HTMLDivElement | null>(null);
  const streamRef = useRef('');
  const idRef = useRef(0);
  const saveTimer = useRef<number | undefined>(undefined);

  const push = useCallback((text: string, kind: LogKind) => {
    if (!text) return;
    idRef.current += 1;
    setLines((prev) => [...prev, { id: idRef.current, text, kind }]);
  }, []);

  const pushText = useCallback((text: string, kind: LogKind) => {
    const t = text.replace(/\r\n/g, '\n').replace(/\s+$/, '');
    if (!t) return;
    for (const line of t.split('\n')) push(line, kind);
  }, [push]);

  const showToast = useCallback((t: string) => {
    setToast(t);
    window.setTimeout(() => setToast(''), 1600);
  }, []);

  /* 启动：读工程库 */
  useEffect(() => {
    void mobileApi.bootstrap()
      .then((b) => {
        setBoot(b);
        let last: { p: string; f?: string } | null = null;
        try { last = JSON.parse(localStorage.getItem('float.mobile.last') || 'null'); } catch { last = null; }
        const hit = last ? b.projects.find((x) => x.path === last!.p) : undefined;
        if (hit) void openProject(hit, last?.f);
        else if (b.projects.length === 1) void openProject(b.projects[0]);
      })
      .catch((e) => push(`读工程库失败：${e}`, 'err'));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  /* ask：内核把「到提问为止的输出」一起送过来，先贴再弹输入条 */
  useEffect(() => mobileApi.onInput((p) => {
    const prev = streamRef.current;
    const out = p.output ?? '';
    const delta = out.startsWith(prev) ? out.slice(prev.length) : out;
    streamRef.current = out;
    if (delta.trim()) pushText(delta, 'out');
    push(`? ${p.prompt}`, 'ask');
    setPrompt({ runId: p.runId, text: p.prompt });
    setAnswer('');
    setConsoleOpen(true);
  }), [push, pushText]);

  /* 文件管理器点 .co 打开：MainActivity 把内容落到 imports/，这里轮询取走建工程。
     轮询是因为 Kotlin 没法主动喊前端；2.5s 一次只 stat 一个文件，几乎不耗电。 */
  const takingRef = useRef(false);
  useEffect(() => {
    let dead = false;
    const take = async () => {
      if (takingRef.current || dead) return;
      takingRef.current = true;
      try {
        const p = await mobileApi.takePendingImport();
        if (!p || dead) return;
        const proj = await mobileApi.importProject(p.name, p.code);
        const b = await mobileApi.bootstrap();
        setBoot(b);
        showToast(`已导入「${proj.name}」`);
      } catch (e) {
        push(`导入失败：${e}`, 'err');
      } finally {
        takingRef.current = false;
      }
    };
    void take();
    const t = window.setInterval(() => void take(), 2500);
    return () => { dead = true; window.clearInterval(t); };
  }, [push, showToast]);

  /* 控制台跟着滚 */
  useEffect(() => {
    const el = logRef.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [lines, prompt]);

  const startPress = useCallback((f: MFile) => {
    pressedLong.current = false;
    window.clearTimeout(pressTimer.current);
    pressTimer.current = window.setTimeout(() => {
      pressedLong.current = true;
      setFileMenu(f);
      setFileName(f.name);
      setSheet('file');
    }, 460);
  }, []);

  const cancelPress = useCallback(() => window.clearTimeout(pressTimer.current), []);

  const openProject = useCallback(async (p: MProject, want?: string) => {
    const entry = (want ? p.files.find((f) => f.path === want) : undefined)
      ?? p.files.find((f) => f.name === 'main.co')
      ?? p.files[0];
    if (!entry) {
      push(`${p.name} 里没有可编辑的文件`, 'err');
      return;
    }
    let src = '';
    try {
      src = await mobileApi.readFile(entry.path);
    } catch (e) {
      push(`打开失败：${e}`, 'err');
      return;
    }
    setProject(p);
    setFile(entry);
    setCode(src);
    setDirty(false);
    setLines([]);
    setPrompt(null);
    streamRef.current = '';
    setSheet('none');
    try { localStorage.setItem('float.mobile.last', JSON.stringify({ p: p.path, f: entry.path })); } catch { /* 存不下就算了 */ }
    // 安卓返回键：进工程时压一层历史，按返回键退回工程库而不是退出 App
    try { history.pushState({ float: 'editor' }, ''); } catch { /* 预览环境无所谓 */ }
  }, [push]);

  const save = useCallback(async (silent = true) => {
    if (!file) return;
    try {
      await mobileApi.saveFile(file.path, code);
      setDirty(false);
      if (!silent) showToast('已保存');
    } catch (e) {
      push(`保存失败：${e}`, 'err');
    }
  }, [code, file, push, showToast]);

  const switchFile = useCallback(async (f: MFile) => {
    if (!file || f.path === file.path) return;
    cursorRef.current[file.path] = edRef.current?.getCursor() ?? 0;
    await save(true);
    try {
      const src = await mobileApi.readFile(f.path);
      setFile(f);
      setCode(src);
      setDirty(false);
      if (project) {
        try { localStorage.setItem('float.mobile.last', JSON.stringify({ p: project.path, f: f.path })); } catch { /* 忽略 */ }
      }
      const pos = cursorRef.current[f.path];
      if (pos != null) window.requestAnimationFrame(() => edRef.current?.setCursor(pos));
    } catch (e) { push(`打开失败：${e}`, 'err'); }
  }, [file, project, push, save]);

  const closeProject = useCallback(() => {
    void save(true);
    setProject(null);
    setFile(null);
    setLines([]);
    setPrompt(null);
    try { localStorage.removeItem('float.mobile.last'); } catch { /* 忽略 */ }
  }, [save]);

  /* 安卓系统返回键 = 退到工程库，而不是直接退出 App */
  useEffect(() => {
    const onPop = () => {
      setProject((cur) => {
        if (!cur) return cur;
        setFile(null);
        setLines([]);
        return null;
      });
    };
    window.addEventListener('popstate', onPop);
    return () => window.removeEventListener('popstate', onPop);
  }, []);

  const goBack = useCallback(() => {
    if (history.state && (history.state as { float?: string }).float === 'editor') history.back();
    else closeProject();
  }, [closeProject]);

  /* 自动保存：停下来 800ms 就写盘，手机上没人会记得按保存 */
  useEffect(() => {
    if (!dirty || !file) return;
    window.clearTimeout(saveTimer.current);
    saveTimer.current = window.setTimeout(() => { void save(true); }, 800);
    return () => window.clearTimeout(saveTimer.current);
  }, [code, dirty, file, save]);

  const run = useCallback(async () => {
    if (!file) return;
    if (running) {
      await mobileApi.stop();
      return;
    }
    await save(true);
    (document.activeElement as HTMLElement | null)?.blur();
    push(`──── 运行 ${file.name} ────`, 'sep');
    streamRef.current = '';
    setPrompt(null);
    setAnswer('');
    setRunning(true);
    setConsoleOpen(true);
    setSteps(0);
    try {
      const r = await mobileApi.run(file.path, code);
      const prev = streamRef.current;
      if (r.output) {
        const delta = r.output.startsWith(prev) ? r.output.slice(prev.length) : r.output;
        if (delta.trim()) pushText(delta, 'out');
      }
      if (r.error) {
        push(`第 ${r.error_line} 行：${r.error}`, 'err');
      } else {
        setSteps(r.steps);
        push(`完成（${r.steps} 步）`, 'dim');
      }
    } catch (e) {
      push(`运行失败：${String(e)}`, 'err');
    }
    setRunning(false);
    setPrompt(null);
  }, [code, file, push, pushText, running, save]);

  const send = useCallback(async () => {
    const p = prompt;
    if (!p) return;
    const v = answer;
    push(`> ${v}`, 'in');
    setPrompt(null);
    setAnswer('');
    if (v.trim()) {
      setAnswers((prev) => {
        const next = [v, ...prev.filter((x) => x !== v)].slice(0, 8);
        try { localStorage.setItem('float.mobile.answers', JSON.stringify(next)); } catch { /* 存不下就算了 */ }
        return next;
      });
    }
    await mobileApi.answer(p.runId, v);
  }, [answer, prompt, push]);

  const setTheme = useCallback((d: boolean) => {
    setDark(d);
    try { localStorage.setItem('float.mobile.theme', d ? 'dark' : 'light'); } catch { /* 忽略 */ }
    void mobileApi.setStatusBar(d).catch(() => undefined);
  }, []);

  useEffect(() => {
    void mobileApi.setStatusBar(dark).catch(() => undefined);
  }, [dark]);

  useEffect(() => {
    if (kb > 0) setConsoleOpen(false);
  }, [kb]);

  useEffect(() => {
    void (async () => {
      try {
        const px = await mobileApi.statusBarHeight();
        if (px > 0) {
          document.documentElement.style.setProperty('--m-safe-top', `${px / (window.devicePixelRatio || 1)}px`);
        }
      } catch { /* 拿不到就退回 env() */ }
    })();
  }, []);

  const insert = useCallback((text: string) => {
    edRef.current?.insert(text);
    setDirty(true);
  }, []);

  /* 片段：把 ${} 当落点，永远从新的一行开始，缩进跟随当前行 */
  const insertSnippet = useCallback((raw: string) => {
    const at = raw.indexOf('${}');
    const text = raw.replace('${}', '');
    const doc = edRef.current?.getValue() ?? '';
    const pos = edRef.current?.getCursor() ?? 0;
    const lineStart = doc.lastIndexOf('\n', Math.max(0, pos - 1)) + 1;
    const prefix = doc.slice(lineStart, pos);
    const atStart = prefix.trim() === '';
    const indent = /^[ \t]*/.exec(prefix)?.[0] ?? '';
    const lines = text.split('\n').map((ln) => indent + ln);
    const lead = atStart ? '' : '\n';
    edRef.current?.insert(lead + lines.join('\n'));
    if (at >= 0) edRef.current?.setCursor(pos + lead.length + indent.length + at);
    setDirty(true);
    setSheet('none');
  }, []);

  const chips = useMemo(() => optionChips(lines), [lines]);

  /* 控制台只挂最近 600 行走 DOM，更早的折叠成一行，点开才全量渲染（几千行不再把手机拖死） */
  const [expandAll, setExpandAll] = useState(false);
  const visible = useMemo(() => {
    if (expandAll || lines.length <= 600) return { lines, hidden: 0 };
    return { lines: lines.slice(-600), hidden: lines.length - 600 };
  }, [lines, expandAll]);

  /* 从一行日志里抠出行号：内核报错是「第 17 行：…」，也兼容 file.co:17: 的写法 */
  const lineOf = useCallback((text: string): number | null => {
    const a = /第\s*(\d+)\s*行/.exec(text);
    if (a) return Number(a[1]);
    const b = /\.(?:co|cw):(\d+)(?::|：|\s|$)/.exec(text);
    if (b) return Number(b[1]);
    return null;
  }, []);

  const jumpTo = useCallback((text: string) => {
    const n = lineOf(text);
    if (!n) return;
    edRef.current?.jumpToLine(n);
    showToast(`跳到第 ${n} 行`);
  }, [lineOf, showToast]);

  /* 从手机里选 .co 直接导入：一个文件一个工程，文件名去掉后缀当工程名 */
  const pickFiles = useCallback(() => fileRef.current?.click(), []);

  const onPicked = useCallback(async (e: React.ChangeEvent<HTMLInputElement>) => {
    const list = Array.from(e.target.files ?? []);
    e.target.value = '';
    if (!list.length) return;
    let ok = 0;
    for (const f of list) {
      try {
        const text = await f.text();
        const name = f.name.replace(/\.(co|cw|txt)$/i, '') || '导入的工程';
        await mobileApi.importProject(name, text);
        ok += 1;
      } catch (err) {
        push(`导入 ${f.name} 失败：${err}`, 'err');
      }
    }
    if (ok) {
      const b = await mobileApi.bootstrap();
      setBoot(b);
      setSheet('none');
      showToast(`已导入 ${ok} 个文件`);
    }
  }, [push, showToast]);

  if (!boot) {
    return (
      <div className="m-root m-boot" data-theme={dark ? 'dark' : 'light'}>
        <div className="m-logo">Float IDE</div>
        <div className="m-boot-sub">正在打开工程库…</div>
      </div>
    );
  }

  /* ── 没进工程：工程库 ── */
  if (!project) {
    return (
      <div className="m-root" data-theme={dark ? 'dark' : 'light'}>
        <header className="m-head">
          <div className="m-head-title">
            <span className="m-brand">Float IDE</span>
            <span className="m-sub">手机版 · {boot.kernel}</span>
          </div>
          <button className="m-icon-btn" onClick={() => setSheet('new')} aria-label="新建工程">
            <Icon d={ICON.plus} />
          </button>
        </header>

        <div className="m-lib">
          <div className="m-lib-hint">工程库</div>
          {boot.projects.length === 0 && (
            <div className="m-empty">还没有工程</div>
          )}
          {boot.projects.map((p) => (
            <button key={p.path} className="m-proj" onClick={() => void openProject(p)}>
              <div className="m-proj-tile">{(p.name || '?').slice(0, 1)}</div>
              <div className="m-proj-body">
                <div className="m-proj-name">{p.name}</div>
                <div className="m-proj-meta">
                  {p.files.length} 个文件 · {p.files.find((f) => f.name === 'main.co') ? 'main.co' : (p.files[0]?.name ?? '空')}
                </div>
              </div>
              <span className="m-chev">›</span>
            </button>
          ))}
          <button className="m-ghost" onClick={pickFiles}>从手机导入 .co</button>
          <button className="m-ghost m-ghost-quiet" onClick={() => setSheet('import')}>粘贴源码</button>
          <button className="m-ghost m-ghost-quiet" onClick={() => setSheet('demo')}>内置示例</button>
          <button className="m-ghost m-ghost-quiet" onClick={() => { void (async () => {
            setSheet('backup');
            try { setBackups(await mobileApi.listBackups()); }
            catch (e) { showToast(`读备份失败：${e}`); }
          })(); }}>备份与恢复</button>
          <input
            ref={fileRef}
            type="file"
            accept=".co,.cw,.txt,text/plain"
            multiple
            style={{ display: 'none' }}
            onChange={(e) => void onPicked(e)}
          />
        </div>
        {renderSheets()}
        {toast && <div className="m-toast">{toast}</div>}
      </div>
    );
  }

  /* ── 进了工程：编辑 + 控制台 ── */
  return (
    <div className="m-root m-edit" data-theme={dark ? 'dark' : 'light'} style={kb ? { paddingBottom: kb } : undefined}>
      <header className="m-head" ref={headRef}>
        <button className="m-icon-btn" onClick={goBack} aria-label="返回工程库">
          <Icon d={ICON.back} />
        </button>
        <div className="m-head-title">
          <span className="m-file">{file?.name ?? 'main.co'}</span>
          <span className="m-sub">{project.name}{dirty ? ' · 未保存' : ' · 已保存'}</span>
        </div>
        <button className="m-icon-btn" onClick={() => setSheet('menu')} aria-label="更多">
          <Icon d={ICON.more} />
        </button>
        <button className={`m-run ${running ? 'is-running' : ''}`} onClick={() => void run()} aria-label={running ? '停止' : '运行'}>
          <Icon d={running ? ICON.stop : ICON.play} size={20} />
          <span>{running ? '停止' : '运行'}</span>
        </button>
      </header>

      <aside className="m-side">
        {project.files.map((f) => (
          <button
            key={f.path}
            className={`m-side-item ${file?.path === f.path ? 'on' : ''}`}
            onClick={() => void switchFile(f)}
          >
            {f.name}
          </button>
        ))}
      </aside>

      <div className="m-chips">
        {project.files.map((f) => (
          <button
            key={f.path}
            className={`m-chip ${file?.path === f.path ? 'on' : ''}`}
            onPointerDown={() => startPress(f)}
            onPointerUp={cancelPress}
            onPointerLeave={cancelPress}
            onClick={() => { if (pressedLong.current) { pressedLong.current = false; return; } void switchFile(f); }}
          >
            {f.name}
            {file?.path === f.path && project.files.length > 1 && (
              <span
                className="m-chip-x"
                onClick={(e) => { e.stopPropagation(); void (async () => {
                  setSheet('file');
                  setFileMenu(f);
                  setFileName(f.name);
                })(); }}
              >×</span>
            )}
          </button>
        ))}
        <button className="m-chip m-chip-new" onClick={() => setSheet('new')} aria-label="新建文件">＋</button>
      </div>

      <div
        className="m-code"
        onPointerDown={(e) => {
          ctxStart.current = { x: e.clientX, y: e.clientY };
          window.clearTimeout(ctxTimer.current);
          const p = { x: e.clientX, y: e.clientY };
          ctxTimer.current = window.setTimeout(() => {
            // 有选区时交给 WebView 原生菜单（复制/剪切/朗读都在那儿），别叠两层
            if ((edRef.current?.selectedText() ?? '').length > 0) return;
            setCtx(p);
          }, 620);
        }}
        onPointerMove={(e) => {
          const s = ctxStart.current;
          if (s && (Math.abs(e.clientX - s.x) > 10 || Math.abs(e.clientY - s.y) > 10)) {
            window.clearTimeout(ctxTimer.current);
          }
        }}
        onPointerUp={() => window.clearTimeout(ctxTimer.current)}
        onPointerCancel={() => window.clearTimeout(ctxTimer.current)}
      >
        <CodeEditor
          ref={edRef}
          value={code}
          fontSize={font}
          dark={dark}
          onChange={(v) => { setCode(v); setDirty(true); }}
        />
      </div>

      {findOpen && (
        <div className="m-find">
          <input
            className="m-find-input"
            value={findText}
            onChange={(e) => setFindText(e.target.value)}
            placeholder="查找"
            autoFocus
          />
          <input
            className="m-find-input"
            value={replaceText}
            onChange={(e) => setReplaceText(e.target.value)}
            placeholder="替换为"
          />
          <div className="m-find-row">
            <button onClick={() => { if (!edRef.current?.findNext(findText, true)) showToast('上面没有了'); }}>上一个</button>
            <button onClick={() => { if (!edRef.current?.findNext(findText)) showToast('没有找到'); }}>下一个</button>
            <button onClick={() => {
              if (!edRef.current?.replaceSelection(findText, replaceText)) { showToast('先选中要替换的那处'); return; }
              edRef.current?.findNext(findText);
            }}>替换</button>
            <button className="m-find-close" onClick={() => setFindOpen(false)}>关闭</button>
          </div>
        </div>
      )}

      <div className="m-symbols">
        <button key="undo" className="m-sym-tool" onClick={() => edRef.current?.undo()} aria-label="撤销">↶</button>
        <button key="redo" className="m-sym-tool" onClick={() => edRef.current?.redo()} aria-label="重做">↷</button>
        <button key="find" className="m-sym-tool" aria-label="查找" onClick={() => setFindOpen((v) => {
          if (!v) {
            const sel = edRef.current?.selectedText() ?? '';
            if (sel && !sel.includes('\n') && sel.length < 60) setFindText(sel);
          }
          return !v;
        })}>⌕</button>
        <button key="comment" className="m-sym-tool m-sym-comment" onClick={() => edRef.current?.toggleComment()} aria-label="注释">//</button>
        <button key="less" className="m-sym-tool" onClick={() => edRef.current?.indentLess()} aria-label="减少缩进">⇤</button>
        <button key="more" className="m-sym-tool" onClick={() => edRef.current?.indentMore()} aria-label="增加缩进">⇥</button>
        <button key="snip" className="m-sym-tool m-sym-snip" onClick={() => setSheet('snip')} aria-label="代码片段">⚡</button>
        {([
          ['Tab', '    '],
          ['"', '"'],
          ['(', '('],
          [')', ')'],
          ['[', '['],
          [']', ']'],
          ['{', '{'],
          ['}', '}'],
          ['+', ' + '],
          ['-', ' - '],
          ['*', ' * '],
          ['/', ' / '],
          ['=', ' = '],
          ['==', ' == '],
          ['!=', ' != '],
          ['<', ' < '],
          ['>', ' > '],
          [';', ';'],
          [':', ': '],
          [',', ', '],
        ] as [string, string][]).map(([label, ins], i) => (
          <button key={i} onClick={() => insert(ins)}>{label}</button>
        ))}
      </div>

      {prompt && (
        <div className="m-ask">
          <div className="m-ask-q">{prompt.text}</div>
          {chips.length > 0 && (
            <div className="m-ask-chips">
              {chips.map((c) => (
                <button key={c.key} onClick={() => { setPrompt(null); push(`> ${c.key}`, 'in'); void mobileApi.answer(prompt.runId, c.key); }}>
                  <b>{c.key}</b>{c.label}
                </button>
              ))}
            </div>
          )}
          <div className="m-ask-row">
            <input
              className="m-ask-input"
              value={answer}
              onChange={(e) => setAnswer(e.target.value)}
              onKeyDown={(e) => { if (e.key === 'Enter') void send(); }}
              placeholder="输入回答"
            />
            <button className="m-ask-send" onClick={() => void send()}>回答</button>
          </div>
          {answers.length > 0 && (
            <div className="m-ask-history">
              {answers.slice(0, 5).map((h) => (
                <button key={h} className="m-hist-chip" onClick={() => setAnswer(h)}>{h}</button>
              ))}
            </div>
          )}
        </div>
      )}

      {!kb && (
        <section className={`m-console ${consoleOpen ? 'open' : 'closed'}`}>
        <div className="m-console-head">
          <button className="m-console-title" onClick={() => setConsoleOpen((v) => !v)}>
            控制台
            <span className="m-console-dot" />
            <span className="m-console-meta">{running ? '运行中' : lines.length ? `${lines.length} 行` : '空'}</span>
          </button>
          <button className="m-console-mini" onClick={() => setConsoleOpen((v) => !v)}>{consoleOpen ? '收起' : '展开'}</button>
          <button className="m-console-mini" onClick={() => { setLines([]); setExpandAll(false); }} disabled={running}>清空</button>
        </div>
        {consoleOpen && (
          <div className="m-console-body" ref={logRef}>
            {lines.length === 0 && <div className="m-console-empty" />}
            {visible.hidden > 0 && (
              <button className="m-line dim m-line-more" onClick={() => setExpandAll(true)}>
                … 上面还有 {visible.hidden} 行
              </button>
            )}
            {visible.lines.map((l) => {
              const jumps = lineOf(l.text) != null;
              return (
                <div
                  key={l.id}
                  className={`m-line ${l.kind}${jumps ? ' m-line-jump' : ''}`}
                  onClick={jumps ? () => jumpTo(l.text) : undefined}
                  role={jumps ? 'button' : undefined}
                >
                  {l.text}
                </div>
              );
            })}
            {running && <div className="m-line dim">…</div>}
          </div>
        )}
      </section>
      )}

      {renderSheets()}
      {ctx && (
        <>
          <div className="m-ctx-mask" onClick={() => setCtx(null)} onContextMenu={(e) => { e.preventDefault(); setCtx(null); }} />
          <div
            className="m-ctx"
            style={{
              left: Math.max(8, Math.min(ctx.x, window.innerWidth - 168)),
              top: Math.max(8, Math.min(ctx.y - 6, window.innerHeight - 210)),
            }}
          >
            <button onClick={() => { void (async () => {
              try {
                const t = await navigator.clipboard.readText();
                if (!t) { showToast('剪贴板是空的'); setCtx(null); return; }
                edRef.current?.insert(t);
                showToast('已粘贴');
              } catch { showToast('读不到剪贴板'); }
              setCtx(null);
            })(); }}>粘贴到这里</button>
            <button onClick={() => { edRef.current?.toggleComment(); setCtx(null); }}>注释当前行</button>
            <button onClick={() => { edRef.current?.selectAll(); setCtx(null); }}>全选</button>
          </div>
        </>
      )}
      {toast && <div className="m-toast">{toast}</div>}
    </div>
  );

  function renderSheets() {
    if (sheet === 'none') return null;
    const close = () => setSheet('none');
    return (
      <div
        className={`m-sheet-mask ${sheet === 'new' || sheet === 'import' || sheet === 'file' ? 'center' : ''}`}
        style={kb ? { bottom: kb } : undefined}
        onClick={close}
      >
        <div className="m-sheet" onClick={(e) => e.stopPropagation()}>
          <div className="m-sheet-bar" />
          {sheet === 'projects' && (
            <>
              <div className="m-sheet-title">工程库</div>
              {boot!.projects.map((p) => (
                <button key={p.path} className="m-sheet-row" onClick={() => void openProject(p)}>
                  <Icon d={ICON.folder} size={18} /><span>{p.name}</span>
                </button>
              ))}
            </>
          )}

          {sheet === 'backup' && (
            <>
              <div className="m-sheet-title">备份与恢复</div>
              {backups.length === 0 && (
                <div className="m-sheet-row static"><span className="m-dimtxt">还没有备份</span></div>
              )}
              {backups.map((b) => (
                <button key={b.path} className="m-sheet-row" onClick={() => { void (async () => {
                  try {
                    const p = await mobileApi.restoreBackup(b.path);
                    const nb = await mobileApi.bootstrap();
                    setBoot(nb);
                    setSheet('none');
                    showToast(`已还原成工程「${p.name}」`);
                  } catch (e) { showToast(String(e)); }
                })(); }}>
                  <Icon d={ICON.folder} size={18} />
                  <span>{b.project}</span>
                  <span className="m-dimtxt" style={{ marginLeft: 'auto' }}>{Math.max(1, Math.round(b.size / 1024))} KB · 还原</span>
                </button>
              ))}
            </>
          )}

          {sheet === 'snip' && (
            <>
              <div className="m-sheet-title">代码片段</div>
              {SNIPPETS.map((s) => (
                <button key={s.label} className="m-sheet-row" onClick={() => insertSnippet(s.code)}>
                  <code className="m-snip-key">{s.label}</code>
                </button>
              ))}
            </>
          )}

          {sheet === 'demo' && (
            <>
              <div className="m-sheet-title">内置示例</div>
              {EXAMPLES.map((ex) => (
                <button key={ex.name} className="m-sheet-row" onClick={() => { void (async () => {
                  try {
                    const p = await mobileApi.importProject(ex.name, ex.code);
                    const b = await mobileApi.bootstrap();
                    setBoot(b);
                    setSheet('none');
                    showToast(`已创建「${p.name}」`);
                  } catch (e) { showToast(String(e)); }
                })(); }}>
                  <Icon d={ICON.file} size={18} />
                  <span>{ex.name.replace('示例·', '')}</span>
                </button>
              ))}
            </>
          )}

          {sheet === 'menu' && (
            <>
              <div className="m-sheet-title">{project?.name ?? '工程'}</div>
              <div className="m-sheet-row static">
                <span>字号</span>
                <span className="m-font-ctl">
                  <button onClick={() => { const f = Math.max(11, font - 1); setFont(f); localStorage.setItem('float.mobile.font', String(f)); }}>A−</button>
                  <b>{font.toFixed(1)}</b>
                  <button onClick={() => { const f = Math.min(22, font + 1); setFont(f); localStorage.setItem('float.mobile.font', String(f)); }}>A＋</button>
                </span>
              </div>
              <div className="m-sheet-row static">
                <span>主题</span>
                <span className="m-font-ctl">
                  <button className={dark ? '' : 'on'} onClick={() => setTheme(false)}>浅色</button>
                  <button className={dark ? 'on' : ''} onClick={() => setTheme(true)}>深色</button>
                </span>
              </div>
              <div className="m-sheet-row static"><span>内核</span><span className="m-dimtxt">{boot!.kernel}</span></div>
              {project && (
                <button className="m-sheet-row" onClick={() => { void (async () => {
                  try {
                    const z = await mobileApi.exportZip(project.path);
                    const ok = await mobileApi.shareFile(z);
                    if (!ok) showToast(`已导出：${z.split(/[\\/]/).slice(-2).join('/')}`);
                  } catch (e) { showToast(String(e)); }
                })(); }}>
                  <Icon d={ICON.folder} size={18} /><span>导出并分享</span>
                </button>
              )}
              {project && (
                <button className="m-sheet-row danger" onClick={() => { void (async () => {
                  await mobileApi.deleteProject(project.path);
                  const b = await mobileApi.bootstrap();
                  setBoot(b);
                  setProject(null);
                  setSheet('none');
                })(); }}>
                  <Icon d={ICON.trash} size={18} /><span>删除这个工程</span>
                </button>
              )}
            </>
          )}

          {sheet === 'file' && fileMenu && (
            <>
              <div className="m-sheet-title">{fileMenu.name}</div>
              <input
                className="m-sheet-input"
                value={fileName}
                onChange={(e) => setFileName(e.target.value)}
                placeholder="文件名，例如 level2.co"
              />
              <div className="m-sheet-actions">
                <button className="m-ghost" onClick={close}>取消</button>
                <button className="m-primary" onClick={() => { void (async () => {
                  try {
                    const nf = await mobileApi.renameFile(fileMenu.path, fileName.trim() || fileMenu.name);
                    const b = await mobileApi.bootstrap();
                    setBoot(b);
                    const proj = b.projects.find((x) => x.path === project?.path) ?? null;
                    if (proj) setProject(proj);
                    if (file?.path === fileMenu.path) {
                      setFile(nf);
                      setCode(await mobileApi.readFile(nf.path));
                      setDirty(false);
                    }
                    setSheet('none');
                    showToast(`已重命名为 ${nf.name}`);
                  } catch (e) { showToast(String(e)); }
                })(); }}>重命名</button>
              </div>
              <button className="m-sheet-row danger" onClick={() => { void (async () => {
                try {
                  await mobileApi.deleteFile(fileMenu.path);
                  const b = await mobileApi.bootstrap();
                  setBoot(b);
                  const proj = b.projects.find((x) => x.path === project?.path) ?? null;
                  setProject(proj);
                  if (file?.path === fileMenu.path) {
                    const next = proj?.files.find((x) => x.path !== fileMenu.path);
                    if (next) {
                      const src = await mobileApi.readFile(next.path);
                      setFile(next);
                      setCode(src);
                      setDirty(false);
                    } else {
                      setFile(null);
                      setCode('');
                    }
                  }
                  setSheet('none');
                  showToast('已删除');
                } catch (e) { showToast(String(e)); }
              })(); }}>
                <Icon d={ICON.trash} size={18} /><span>删除这个文件</span>
              </button>
            </>
          )}

          {(sheet === 'new' || sheet === 'import') && (
            <>
              <div className="m-sheet-title">{sheet === 'new' ? (project ? '新建文件' : '新建工程') : '导入源码'}</div>
              <input
                className="m-sheet-input"
                value={newName}
                onChange={(e) => setNewName(e.target.value)}
                placeholder={sheet === 'new' && project ? '文件名' : '工程名'}
                autoFocus
              />
              {sheet === 'import' && (
                <>
                  <button className="m-ghost m-pick-file" onClick={pickFiles}>从手机里选 .co 文件</button>
                  <textarea
                    className="m-sheet-code"
                    value={importCode}
                    onChange={(e) => setImportCode(e.target.value)}
                    placeholder="源码"
                    spellCheck={false}
                  />
                </>
              )}
              <div className="m-sheet-actions">
                <button className="m-ghost" onClick={close}>取消</button>                <button className="m-primary" onClick={() => { void (async () => {
                  try {
                    if (sheet === 'new' && project) {
                      const f = await mobileApi.newFile(project.path, newName || '未命名.co');
                      const b = await mobileApi.bootstrap();
                      setBoot(b);
                      setProject(b.projects.find((x) => x.path === project.path) ?? project);
                      setFile(f);
                      setCode('/* 新文件 */\n');
                      setDirty(false);
                    } else if (sheet === 'new') {
                      const p = await mobileApi.newProject(newName || '未命名');
                      const b = await mobileApi.bootstrap();
                      setBoot(b);
                      await openProject(b.projects.find((x) => x.path === p.path) ?? p);
                    } else {
                      const p = await mobileApi.importProject(newName || '导入的工程', importCode);
                      const b = await mobileApi.bootstrap();
                      setBoot(b);
                      await openProject(b.projects.find((x) => x.path === p.path) ?? p);
                    }
                    setNewName('');
                    setImportCode('');
                    setSheet('none');
                  } catch (e) { showToast(String(e)); }
                })(); }}>
                  {sheet === 'new' ? '创建' : '导入'}
                </button>
              </div>
            </>
          )}
          <button className="m-sheet-close" onClick={close} aria-label="关闭"><Icon d={ICON.close} size={18} /></button>
        </div>
      </div>
    );
  }
}
