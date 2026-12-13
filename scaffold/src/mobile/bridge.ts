/* Float IDE 手机版的桥。
 *
 * 手机壳（Android）里走 Tauri invoke；在浏览器里预览（`?mobile=1`）时走一份
 * 内存里的假工程，保证界面不白屏、布局能被截图检查。真跑代码永远在壳里。 */

import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

export type MFile = { name: string; path: string; size: number };
export type MProject = { name: string; path: string; files: MFile[] };
export type Bootstrap = { root: string; projects: MProject[]; kernel: string };

export type RunResult = {
  output: string;
  reports: string[];
  error: string | null;
  error_line: number;
  steps: number;
  needInput: string | null;
  runId?: string;
};

export function isTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

/** 手机版界面：Android 壳里，或显式 ?mobile=1（浏览器预览用）。 */
export function isMobileUI(): boolean {
  if (typeof window === 'undefined') return false;
  if (new URLSearchParams(location.search).has('mobile')) return true;
  return /Android/i.test(navigator.userAgent) && isTauri();
}

/* ── 浏览器预览用的假工程 ── */
const DEMO_CODE = `/* 预览模式：这里是假的运行结果，真机上是真内核。 */
print("欢迎来到恶魔轮盘")
print("1 普通（打三回合）   2 无尽")
ask "选模式"
`;

let mockProjects: MProject[] = [
  {
    name: '恶魔轮盘',
    path: '/mock/恶魔轮盘',
    files: [{ name: 'main.co', path: '/mock/恶魔轮盘/main.co', size: DEMO_CODE.length }],
  },
  {
    name: '我的第一个工程',
    path: '/mock/我的第一个工程',
    files: [{ name: 'main.co', path: '/mock/我的第一个工程/main.co', size: 64 }],
  },
];

const mockSources: Record<string, string> = {
  '/mock/恶魔轮盘/main.co': DEMO_CODE,
  '/mock/我的第一个工程/main.co': 'print("你好，Copper")\n',
};

const mockListeners = new Set<(p: { runId: string; prompt: string; output: string }) => void>();

export const mobileApi = {
  async bootstrap(): Promise<Bootstrap> {
    if (!isTauri()) {
      return { root: '/mock', projects: mockProjects, kernel: 'Copper 1.9.8（预览）' };
    }
    return invoke<Bootstrap>('mobile_bootstrap');
  },

  async readFile(path: string): Promise<string> {
    if (!isTauri()) return mockSources[path] ?? '';
    return invoke<string>('mobile_read_file', { path });
  },

  async saveFile(path: string, contents: string): Promise<number> {
    if (!isTauri()) {
      mockSources[path] = contents;
      return contents.length;
    }
    return invoke<number>('mobile_save_file', { path, contents });
  },

  async newProject(name: string): Promise<MProject> {
    if (!isTauri()) {
      const p: MProject = {
        name,
        path: `/mock/${name}`,
        files: [{ name: 'main.co', path: `/mock/${name}/main.co`, size: 64 }],
      };
      mockSources[p.files[0].path] = 'print("新工程")\n';
      mockProjects = [...mockProjects, p];
      return p;
    }
    return invoke<MProject>('mobile_new_project', { name });
  },

  async importProject(name: string, code: string): Promise<MProject> {
    if (!isTauri()) {
      const p: MProject = {
        name,
        path: `/mock/${name}`,
        files: [{ name: 'main.co', path: `/mock/${name}/main.co`, size: code.length }],
      };
      mockSources[p.files[0].path] = code;
      mockProjects = [...mockProjects, p];
      return p;
    }
    return invoke<MProject>('mobile_import_project', { name, code });
  },

  /** 文件管理器点 .co 打开：MainActivity 落到 imports/pending.co，这里取走 */
  async takePendingImport(): Promise<{ name: string; code: string } | null> {
    if (!isTauri()) return null;
    return invoke<{ name: string; code: string } | null>('mobile_take_pending_import');
  },

  /** 状态栏图标明暗跟着主题走 */
  async setStatusBar(dark: boolean): Promise<void> {
    if (!isTauri()) return;
    return invoke<void>('mobile_set_status_bar', { dark });
  },

  async statusBarHeight(): Promise<number> {
    if (!isTauri()) return 0;
    return invoke<number>('mobile_status_bar_height');
  },

  async newFile(project: string, name: string): Promise<MFile> {    if (!isTauri()) {
      return { name, path: `${project}/${name}`, size: 10 };
    }
    return invoke<MFile>('mobile_new_file', { project, name });
  },

  async deleteFile(path: string): Promise<void> {
    if (!isTauri()) {
      delete mockSources[path];
      return;
    }
    return invoke<void>('mobile_delete_file', { path });
  },

  async renameFile(path: string, name: string): Promise<MFile> {
    if (!isTauri()) {
      const code = mockSources[path] ?? '';
      delete mockSources[path];
      const np = `${path.slice(0, path.lastIndexOf('/'))}/${name}`;
      mockSources[np] = code;
      return { name, path: np, size: code.length };
    }
    return invoke<MFile>('mobile_rename_file', { path, name });
  },

  /** 打 zip 到 App 私有 exports/，返回绝对路径（暂不弹系统分享） */
  async exportZip(path: string): Promise<string> {
    if (!isTauri()) return '(预览模式不导出)';
    return invoke<string>('mobile_export_zip', { path });
  },

  async shareFile(path: string): Promise<boolean> {
    if (!isTauri()) return false;
    return invoke<boolean>('mobile_share_file', { path });
  },

  async listBackups(): Promise<{ name: string; path: string; size: number; project: string }[]> {
    if (!isTauri()) return [];
    return invoke<{ name: string; path: string; size: number; project: string }[]>('mobile_list_backups');
  },

  async restoreBackup(path: string): Promise<MProject> {
    if (!isTauri()) throw new Error('预览模式不能还原');
    return invoke<MProject>('mobile_restore_backup', { path });
  },

  async renameProject(path: string, name: string): Promise<string> {
    if (!isTauri()) return path;
    return invoke<string>('mobile_rename_project', { path, name });
  },

  async deleteProject(path: string): Promise<void> {
    if (!isTauri()) {
      mockProjects = mockProjects.filter((p) => p.path !== path);
      return;
    }
    return invoke<void>('mobile_delete_project', { path });
  },

  async run(file: string, source: string): Promise<RunResult> {
    if (!isTauri()) {
      // 预览：假装跑了一遍，好让截图里能看到控制台 + ask 输入条的样子
      const out = '欢迎来到恶魔轮盘\n1 普通（打三回合）   2 无尽（一直打，越打越狠）\n';
      window.setTimeout(() => {
        mockListeners.forEach((cb) => cb({ runId: 'mock-run', prompt: '选模式', output: out }));
      }, 300);
      await new Promise((r) => setTimeout(r, 700));
      return {
        output: out,
        reports: [],
        error: null,
        error_line: 0,
        steps: 128,
        needInput: '选模式',
      };
    }
    return invoke<RunResult>('lang_run', { file, source, inputs: [], extra: {} });
  },

  async answer(runId: string, value: string): Promise<boolean> {
    if (!isTauri()) return true;
    return invoke<boolean>('lang_input', { runId, answer: value });
  },

  async stop(): Promise<boolean> {
    if (!isTauri()) return true;
    return invoke<boolean>('lang_stop');
  },

  /** ask 到达：payload 带「到提问为止已经打印的东西」，界面先贴这段再弹输入框。 */
  onInput(cb: (p: { runId: string; prompt: string; output: string }) => void): () => void {
    if (!isTauri()) {
      mockListeners.add(cb);
      return () => mockListeners.delete(cb);
    }
    let un: (() => void) | undefined;
    let dead = false;
    void listen<{ runId: string; prompt: string; output: string }>('float-input-request', (e) => {
      if (!dead && e.payload) cb(e.payload);
    }).then((fn) => {
      if (dead) fn();
      else un = fn;
    });
    return () => {
      dead = true;
      un?.();
    };
  },
};
