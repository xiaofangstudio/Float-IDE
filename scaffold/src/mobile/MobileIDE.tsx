/* Float IDE 手机版：竖屏、一个工程、一个文件、一条控制台。
 *
 * 设计取舍（第一版）：
 *  - 不做文件树 / 多标签 / 分栏：手机上 6 寸屏幕塞不下，也几乎用不到。
 *  - 工程库是 App 私有目录，点一下进工程，进去就是 main.co。
 *  - 运行 = 真内核（float-lang 交叉编译到 arm64），不是模拟。
 *  - 控制台永不自动清空，只有点「清空」才清。
 *  - ask 弹底部输入条，并把最近输出里的「1 xxx / 2 xxx」变成可点的按钮。 */

import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { mobileApi, type Bootstrap, type MFile, type MProject } from './bridge';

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
  const [sheet, setSheet] = useState<'none' | 'projects' | 'menu' | 'new' | 'import'>('none');
  const [newName, setNewName] = useState('');
  const [importCode, setImportCode] = useState('');
  const [font, setFont] = useState<number>(() => Number(localStorage.getItem('float.mobile.font') || 13.5));
  const [toast, setToast] = useState('');
  const [steps, setSteps] = useState(0);

  const taRef = useRef<HTMLTextAreaElement | null>(null);
  const gutterRef = useRef<HTMLDivElement | null>(null);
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
        if (b.projects.length === 1) void openProject(b.projects[0]);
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

  /* 控制台跟着滚 */
  useEffect(() => {
    const el = logRef.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [lines, prompt]);

  const openProject = useCallback(async (p: MProject) => {
    const entry = p.files.find((f) => f.name === 'main.co') ?? p.files[0];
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

  const closeProject = useCallback(() => {
    void save(true);
    setProject(null);
    setFile(null);
    setLines([]);
    setPrompt(null);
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
    await mobileApi.answer(p.runId, v);
  }, [answer, prompt, push]);

  const insert = useCallback((text: string) => {
    const ta = taRef.current;
    if (!ta) return;
    const s = ta.selectionStart;
    const e = ta.selectionEnd;
    const next = code.slice(0, s) + text + code.slice(e);
    setCode(next);
    setDirty(true);
    window.requestAnimationFrame(() => {
      ta.focus();
      ta.selectionStart = ta.selectionEnd = s + text.length;
    });
  }, [code]);

  const onKeyDown = useCallback((e: React.KeyboardEvent<HTMLTextAreaElement>) => {
    const ta = e.currentTarget;
    if (e.key === 'Tab') {
      e.preventDefault();
      insert('    ');
      return;
    }
    if (e.key === 'Enter') {
      const s = ta.selectionStart;
      const before = code.slice(0, s);
      const lineStart = before.lastIndexOf('\n') + 1;
      const indent = (before.slice(lineStart).match(/^ */) || [''])[0];
      e.preventDefault();
      insert('\n' + indent);
      return;
    }
    if (e.key === 'Backspace' && ta.selectionStart === ta.selectionEnd) {
      // 缩进按 4 格删：手机上一个一个删空格太要命
      const s = ta.selectionStart;
      const lineStart = code.lastIndexOf('\n', s - 1) + 1;
      const seg = code.slice(lineStart, s);
      if (seg.length > 0 && /^ +$/.test(seg) && seg.length % 4 === 0) {
        e.preventDefault();
        const next = code.slice(0, s - 4) + code.slice(s);
        setCode(next);
        setDirty(true);
        window.requestAnimationFrame(() => { ta.selectionStart = ta.selectionEnd = s - 4; });
      }
    }
  }, [code, insert]);

  const lineCount = useMemo(() => code.split('\n').length, [code]);
  const chips = useMemo(() => optionChips(lines), [lines]);

  if (!boot) {
    return (
      <div className="m-root m-boot">
        <div className="m-logo">Float</div>
        <div className="m-boot-sub">正在打开工程库…</div>
      </div>
    );
  }

  /* ── 没进工程：工程库 ── */
  if (!project) {
    return (
      <div className="m-root">
        <header className="m-head">
          <div className="m-head-title">
            <span className="m-brand">Float</span>
            <span className="m-sub">手机版 · {boot.kernel}</span>
          </div>
          <button className="m-icon-btn" onClick={() => setSheet('new')} aria-label="新建工程">
            <Icon d={ICON.plus} />
          </button>
        </header>

        <div className="m-lib">
          <div className="m-lib-hint">工程库</div>
          {boot.projects.length === 0 && (
            <div className="m-empty">
              还没有工程。点右上角 ＋ 新建一个，或者用下面的「导入源码」。
            </div>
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
          <button className="m-ghost" onClick={() => setSheet('import')}>导入源码</button>
          <div className="m-foot-note">工程存在 App 自己的目录里，卸载才会删掉。</div>
        </div>
        {renderSheets()}
        {toast && <div className="m-toast">{toast}</div>}
      </div>
    );
  }

  /* ── 进了工程：编辑 + 控制台 ── */
  return (
    <div className="m-root m-edit">
      <header className="m-head">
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

      <div className="m-chips">
        {project.files.map((f) => (
          <button
            key={f.path}
            className={`m-chip ${file?.path === f.path ? 'on' : ''}`}
            onClick={() => { void (async () => {
              await save(true);
              try {
                const src = await mobileApi.readFile(f.path);
                setFile(f);
                setCode(src);
                setDirty(false);
              } catch (e) { push(`打开失败：${e}`, 'err'); }
            })(); }}
          >{f.name}</button>
        ))}
        <button className="m-chip m-chip-new" onClick={() => setSheet('new')} aria-label="新建文件">＋</button>
      </div>

      <div className="m-code">
        <div className="m-gutter" ref={gutterRef}>
          {Array.from({ length: lineCount }, (_, i) => <div key={i}>{i + 1}</div>)}
        </div>
        <textarea
          ref={taRef}
          className="m-ta"
          style={{ fontSize: font, lineHeight: 1.62 }}
          value={code}
          wrap="off"
          spellCheck={false}
          autoCapitalize="off"
          autoCorrect="off"
          onChange={(e) => { setCode(e.target.value); setDirty(true); }}
          onKeyDown={onKeyDown}
          onScroll={(e) => { if (gutterRef.current) gutterRef.current.scrollTop = e.currentTarget.scrollTop; }}
        />
      </div>

      <div className="m-symbols">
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
          ['=', ' = '],
          ['，', '，'],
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
        </div>
      )}

      <section className={`m-console ${consoleOpen ? 'open' : 'closed'}`}>
        <div className="m-console-head">
          <button className="m-console-title" onClick={() => setConsoleOpen((v) => !v)}>
            控制台
            <span className="m-console-dot" />
            <span className="m-console-meta">{running ? '运行中' : lines.length ? `${lines.length} 行` : '空'}</span>
          </button>
          <button className="m-console-mini" onClick={() => setConsoleOpen((v) => !v)}>{consoleOpen ? '收起' : '展开'}</button>
          <button className="m-console-mini" onClick={() => setLines([])} disabled={running}>清空</button>
        </div>
        {consoleOpen && (
          <div className="m-console-body" ref={logRef}>
            {lines.length === 0 && <div className="m-console-empty">运行时这里会出东西。不会被自动清掉。</div>}
            {lines.map((l) => (
              <div key={l.id} className={`m-line ${l.kind}`}>{l.text}</div>
            ))}
            {running && <div className="m-line dim">…</div>}
          </div>
        )}
      </section>

      {renderSheets()}
      {toast && <div className="m-toast">{toast}</div>}
    </div>
  );

  function renderSheets() {
    if (sheet === 'none') return null;
    const close = () => setSheet('none');
    return (
      <div className="m-sheet-mask" onClick={close}>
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
              <div className="m-sheet-row static"><span>内核</span><span className="m-dimtxt">{boot!.kernel}</span></div>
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

          {(sheet === 'new' || sheet === 'import') && (
            <>
              <div className="m-sheet-title">{sheet === 'new' ? (project ? '新建文件' : '新建工程') : '导入源码'}</div>
              <input
                className="m-sheet-input"
                value={newName}
                onChange={(e) => setNewName(e.target.value)}
                placeholder={sheet === 'new' && project ? '文件名，例如 level2.co' : '工程名'}
                autoFocus
              />
              {sheet === 'import' && (
                <textarea
                  className="m-sheet-code"
                  value={importCode}
                  onChange={(e) => setImportCode(e.target.value)}
                  placeholder="把 .co 的整段源码粘进来"
                  spellCheck={false}
                />
              )}
              <div className="m-sheet-actions">
                <button className="m-ghost" onClick={close}>取消</button>
                <button className="m-primary" onClick={() => { void (async () => {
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
