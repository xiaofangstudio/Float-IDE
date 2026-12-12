/* 偏好设置：主题（浅色 / 深色 / 跟随系统）、字号、缩进、换行、自动保存、默认运行方式。
 * 存在 localStorage，改动即时生效，并通过事件通知编辑器。 */

export type ThemeMode = 'light' | 'dark' | 'system';

export type Settings = {
  theme: ThemeMode;
  fontSize: number;
  tabSize: number;
  wordWrap: boolean;
  autoSave: boolean;
  /** F5 默认运行方式：interpret = 解释运行（字节码 VM，像 Python 一样直接跑），
   *  aot = 编译运行（编成原生 exe 再跑）。断点调试固定走 F6，不受这里影响。 */
  runMode: 'interpret' | 'aot';
  /** 紧凑模式：行高、内边距更小，一屏塞更多信息（真 IDE 默认更紧凑） */
  compact: boolean;
  /** 界面动画：面板淡入、按钮悬停位移等 */
  animations: boolean;
  /** 补全弹窗右侧的文档说明面板 */
  suggestDocs: boolean;
  /** 智能补全：本地统计模型（不进源码、不联网），按上文与当前作用域重排候选。
   *  默认开启；增量学习 + 空闲重建，常驻开销可以忽略（见 smartComplete.ts）。 */
  smartComplete: boolean;
  /** 行内续写：行尾空格后给一个词的灰色建议，Tab 接受（本地统计模型给的） */
  inlineSuggest: boolean;
  /** AI 前台演示：外部 AI 通过 MCP 改工程时，屏幕上画出鼠标、点一下、
   *  被改的行闪绿/闪红，右下角滚动实况。关掉只是不演，不影响 AI 真的改文件。 */
  aiStage: boolean;
};

const KEY = 'float.settings';
export const SETTINGS_EVENT = 'float:settings-changed';

export const DEFAULT_SETTINGS: Settings = {
  theme: 'light',
  fontSize: 14,
  tabSize: 4,
  wordWrap: false,
  autoSave: true,
  runMode: 'interpret',
  compact: false,
  animations: true,
  suggestDocs: true,
  smartComplete: true,
  inlineSuggest: true,
  aiStage: true
};

export function loadSettings(): Settings {
  try {
    const raw = window.localStorage.getItem(KEY);
    if (!raw) return { ...DEFAULT_SETTINGS };
    const s = JSON.parse(raw) as Partial<Settings>;
    return {
      theme: s.theme === 'dark' || s.theme === 'system' ? s.theme : 'light',
      fontSize: typeof s.fontSize === 'number' ? Math.min(28, Math.max(10, s.fontSize)) : DEFAULT_SETTINGS.fontSize,
      tabSize: typeof s.tabSize === 'number' ? Math.min(8, Math.max(2, s.tabSize)) : DEFAULT_SETTINGS.tabSize,
      wordWrap: typeof s.wordWrap === 'boolean' ? s.wordWrap : DEFAULT_SETTINGS.wordWrap,
      autoSave: typeof s.autoSave === 'boolean' ? s.autoSave : DEFAULT_SETTINGS.autoSave,
      /* 老版本存的是 compile / aot / debug：compile 与 debug 都归到解释运行。
         aot 保持不变。 */
      runMode: s.runMode === 'aot' ? 'aot' : 'interpret',
      compact: typeof s.compact === 'boolean' ? s.compact : DEFAULT_SETTINGS.compact,
      animations: typeof s.animations === 'boolean' ? s.animations : DEFAULT_SETTINGS.animations,
      suggestDocs: typeof s.suggestDocs === 'boolean' ? s.suggestDocs : DEFAULT_SETTINGS.suggestDocs,
      smartComplete: typeof s.smartComplete === 'boolean' ? s.smartComplete : DEFAULT_SETTINGS.smartComplete,
      inlineSuggest: typeof s.inlineSuggest === 'boolean' ? s.inlineSuggest : DEFAULT_SETTINGS.inlineSuggest,
      aiStage: typeof s.aiStage === 'boolean' ? s.aiStage : DEFAULT_SETTINGS.aiStage
    };
  } catch {
    return { ...DEFAULT_SETTINGS };
  }
}

export function saveSettings(s: Settings): void {
  try { window.localStorage.setItem(KEY, JSON.stringify(s)); } catch { /* 忽略 */ }
  window.dispatchEvent(new CustomEvent<Settings>(SETTINGS_EVENT, { detail: s }));
}

export function resolvedTheme(mode: ThemeMode): 'light' | 'dark' {
  if (mode === 'system') {
    return window.matchMedia?.('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
  }
  return mode;
}

export function applySettings(s: Settings): void {
  const theme = resolvedTheme(s.theme);
  const root = document.documentElement;
  root.dataset.theme = theme;
  root.style.colorScheme = theme;
  /* 视觉偏好也走 data 属性，CSS 里用 [data-compact='1'] 覆盖间距即可，
     不用在组件里到处传 prop。 */
  root.dataset.compact = s.compact ? '1' : '0';
  root.dataset.motion = s.animations ? '1' : '0';
  root.dataset.suggestDocs = s.suggestDocs ? '1' : '0';
  window.dispatchEvent(new CustomEvent<Settings>(SETTINGS_EVENT, { detail: s }));
}

/** 跟随系统时，系统切换要跟着变 */
export function watchSystemTheme(getMode: () => ThemeMode): () => void {
  const mq = window.matchMedia?.('(prefers-color-scheme: dark)');
  if (!mq) return () => {};
  const onChange = (): void => {
    if (getMode() === 'system') document.documentElement.dataset.theme = mq.matches ? 'dark' : 'light';
  };
  mq.addEventListener('change', onChange);
  return () => mq.removeEventListener('change', onChange);
}
