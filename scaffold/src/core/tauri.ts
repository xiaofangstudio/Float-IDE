import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { FileEntry, RecentItem } from './types';

export type McpStatus = { running: boolean; port: number; project: string; tools: string[] };

/* Tauri 命令封装（Float IDE）：文件 / 工程 / 终端 / Git。 */

export { listen };

/** 是不是跑在 Tauri 桌面壳里（浏览器 demo 里为 false）。
 *  全工程只此一处判断，别各文件自己写一份。 */
export function isTauriEnv(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export const api = {
  /* 文件 */
  fsList: (dir: string) => invoke<FileEntry[]>('fs_list', { dir }),
  /** 开始监视工程目录（.cw/.json/.txt 的增删改），变更通过 fs:changed 事件推送 */
  fsWatchStart: (project: string) =>
    invoke<{ watching: boolean; root: string }>('fs_watch_start', { project }),
  fsRead: (path: string) => invoke<string>('fs_read', { path }),
  /** 图片读成 data URL（base64），给资源管理器预览用 */
  fsReadB64: (path: string) => invoke<{ mime: string; b64: string; size: number }>('fs_read_b64', { path }),
  fsWrite: (path: string, contents: string) => invoke<void>('fs_write', { path, contents }),
  /** 文件指纹（mtime+大小），用于检测磁盘内容是否被别的进程改动 */
  fsStat: (path: string) => invoke<{ mtimeMs: number; size: number; exists: boolean }>('fs_stat', { path }),
  /** 带版本校验的写：expectMtimeMs 与磁盘不符时抛 CONFLICT，绝不静默覆盖 */
  fsWriteChecked: (path: string, contents: string, expectMtimeMs: number) =>
    invoke<{ mtimeMs: number; size: number; exists: boolean }>(
      'fs_write_checked', { path, contents, expectMtimeMs }),
  fsMkdir: (path: string) => invoke<void>('fs_mkdir', { path }),

  /* 宿主信息：os.getenv / os.args / os.pid / os.runcmd 在 F6 里靠这一组拿数据。
   * 一次性打包返回，前端缓存，不必每次调用都问一遍。 */
  hostInfo: () =>
    invoke<{
      pid: number;
      platform: string;
      cwd: string;
      temp: string;
      home: string;
      ip: string;
      args: string[];
      env: Record<string, string>;
    }>('host_info'),
  hostSetenv: (key: string, value: string) => invoke<boolean>('host_setenv', { key, value }),
  hostRunCmd: (cmd: string, dir?: string) =>
    invoke<{ code: number; out: string }>('host_run_cmd', { cmd, dir: dir ?? null }),
  /** HTTP 走宿主：WebView 里的 fetch 会被 CORS 拦，宿主这条和 Rust 内核完全同一条路 */
  hostFetch: (method: string, url: string, body?: string) =>
    invoke<string>('host_fetch', { method, url, body: body ?? null }),

  /* 工程占用锁：防止两个 Float IDE 同时改同一个工程 */
  lockAcquire: (dir: string, id: string) =>
    invoke<{ id: string; ts: number; pid: number }>('project_lock_acquire', { dir, id }),
  lockTouch: (dir: string, id: string) => invoke<boolean>('project_lock_touch', { dir, id }),
  lockRelease: (dir: string, id: string) => invoke<void>('project_lock_release', { dir, id }),
  fsRename: (from: string, to: string) => invoke<void>('fs_rename', { from, to }),
  fsDelete: (path: string) => invoke<void>('fs_delete', { path }),

  /* 语言内核（Rust） */
  langRun: (
    file: string,
    source: string,
    inputs: string[] = [],
    /** 当前所有打开的文件（路径 → 源码）：没存盘的库文件也能被 import 到 */
    extra: Record<string, string> = {}
  ) =>
    invoke<{
      output: string;
      reports: string[];
      error: string | null;
      error_line: number;
      steps: number;
      /** 有值 = 脚本停在某个 ask 上等人回答 */
      needInput: string | null;
      /** 这一轮的运行号：界面对上「ask 前已经流式贴出来的那段」，结尾不重复刷 */
      runId?: string;
    }>('lang_run', { file, source, inputs, extra }),
  /** 把 ask 的答案送回正在阻塞等待的那次运行 */
  langInput: (runId: string, answer: string) =>
    invoke<boolean>('lang_input', { runId, answer }),
  /** 停止当前运行（Shift+F5 / 红色停止按钮）：VM 在循环检查点上退出 */
  langStop: () => invoke<boolean>('lang_stop'),
  /** AOT 运行：编成原生 exe 再跑（设置里 F5 可选 VM / AOT），按内容缓存产物 */
  copperRunAot: (file: string, forceRebuild = false) =>
    invoke<{
      ok: boolean;
      exe: string;
      millis: number;
      code: number;
      error: string;
      compiled: boolean;
      compile_ms: number;
    }>('copper_run_aot', { file, forceRebuild }),
  /** AOT 产物的 ask 回填：写进子进程 stdin */
  copperAotInput: (runId: string, answer: string) =>
    invoke<boolean>('copper_aot_input', { runId, answer }),
  copperAotStop: () => invoke<boolean>('copper_aot_stop'),
  /** 当前进程占用内存（字节）：状态栏右下角那个"多少 MB" */
  sysinfoMem: () => invoke<number>('sysinfo_mem'),
  langCheck: (file: string, source: string) =>
    invoke<{ severity: 'error' | 'warning' | 'info'; message: string; line: number; col: number }[]>(
      'lang_check', { file, source }
    ),

  /* 工程 */
  projectNew: (dir: string, name: string, files: Record<string, string>) =>
    invoke<string>('project_new', { args: { dir, name, files } }),
  projectExportZip: (projectDir: string, outPath: string) =>
    invoke<void>('project_export_zip', { projectDir, outPath }),
  projectImportZip: (zipPath: string, destDir: string) =>
    invoke<string>('project_import_zip', { zipPath, destDir }),
  pickFolder: (title: string) => invoke<string | null>('pick_folder', { title }),
  /** 选单个文件（.co / .cw 之类）。"打开"以前只能选文件夹，所以根本看不到脚本文件 */
  pickOpenFile: (title: string, exts: string[] = ['co', 'cw', 'md', 'txt']) =>
    invoke<string | null>('pick_open_file', { title, exts }),
  /** 启动参数里带进来的路径（双击 .co / .cw 打开时） */
  startupPath: () => invoke<string | null>('startup_path'),
  pickSaveFile: (title: string, defaultName: string, ext: string) =>
    invoke<string | null>('pick_save_file', { title, defaultName, ext }),
  openPath: (path: string) => invoke<void>('open_path', { path }),
  pickImage: (title: string) => invoke<string | null>('pick_image', { title }),
  detectEnv: () => invoke<{ edge: string | null; chrome: string | null }>('detect_env'),

  /* 最近工程 */
  recentGet: () => invoke<RecentItem[]>('recent_get'),
  recentPush: (path: string, name: string) => invoke<void>('recent_push', { path, name }),
  recentRemove: (path: string) => invoke<void>('recent_remove', { path }),

  /* 终端（ConPTY） */
  ptyCreate: (id: string, cwd: string, rows: number, cols: number) =>
    invoke<void>('pty_create', { id, cwd, rows, cols }),
  ptyWrite: (id: string, data: string) => invoke<void>('pty_write', { id, data }),
  ptyResize: (id: string, cols: number, rows: number) => invoke<void>('pty_resize', { id, cols, rows }),
  ptyClose: (id: string) => invoke<void>('pty_close', { id }),

  /* 插件 */
  pluginRootDir: () => invoke<string>('plugin_root_dir'),
  pluginScan: () => invoke<{ id: string; dir: string; manifest: string; error: string | null }[]>('plugin_scan'),
  pluginReadFile: (id: string, rel: string) => invoke<string>('plugin_read_file', { id, rel }),
  pluginWriteFile: (id: string, rel: string, contents: string) =>
    invoke<void>('plugin_write_file', { id, rel, contents }),
  pluginInstallDir: (src: string) => invoke<string>('plugin_install_dir', { src }),
  pluginUninstall: (id: string) => invoke<void>('plugin_uninstall', { id }),
  pluginReveal: () => invoke<void>('plugin_reveal'),
  pluginStatePath: () => invoke<{ path: string }>('plugin_state_path'),
  pluginRegistry: () => invoke<{
    id: string; name: string; version: string; publisher: string;
    description: string; tags: string[]; localPath: string;
  }[]>('plugin_registry'),

  /* MCP */
  mcpStart: (port: number, project: string) =>
    invoke<McpStatus>('mcp_start', { port, project }),
  mcpStop: () => invoke<void>('mcp_stop'),
  mcpStatus: () => invoke<McpStatus>('mcp_status'),
  mcpLog: () => invoke<string[]>('mcp_log'),
  mcpReply: (id: string, result: string) => invoke<void>('mcp_reply', { id, result }),

  /* Git */
  gitAvailable: () => invoke<boolean>('git_available'),
  gitRun: (dir: string, args: string[]) =>
    invoke<{ code: number; stdout: string; stderr: string }>('git_run', { dir, args }),

  /* 文件关联（Windows 用户级注册表）：让资源管理器给 .co 显示图标、双击能打开 */
  assocStatus: () => invoke<boolean>('assoc_status'),
  assocRegister: () => invoke<void>('assoc_register'),
  assocUnregister: () => invoke<void>('assoc_unregister'),

  /* Copper 环境（第 3 步）：IDE 不再自带一套编译，而是读环境里的编译器。
   * 三件事：查环境、列环境里的编译器、用环境把 .co 编成原生 exe。
   * 环境缺失时后端返回 found=false，前端要明说"先装环境"，不准静默退回内置实现。 */
  copperEnvInfo: () => invoke<CopperEnvInfo>('copper_env_info'),
  copperEnvCompilers: () => invoke<CopperCompilerInfo[]>('copper_env_compilers'),
  /** 手动指定环境目录（会校验；记在配置里，下次启动照旧生效） */
  copperEnvSet: (home: string) => invoke<CopperEnvInfo>('copper_env_set', { home }),
  /** 清掉手动指定，回到自动查找 */
  copperEnvClear: () => invoke<CopperEnvInfo>('copper_env_clear'),
  /** 从下载的安装包（zip）铺开环境；不给路径就自己在下载/桌面里找最新的 Copper*.zip */
  copperEnvInstall: (zip?: string) => invoke<CopperEnvInfo>('copper_env_install', { zip: zip ?? null }),
  /** 手选一个 colang exe 绑上（设置页「查找 Copper」）。解释器叫 colang，不叫 copper */
  copperEnvBindCompiler: (path: string) => invoke<CopperEnvInfo>('copper_env_bind_compiler', { path }),
  /** 解除手选，回到自动查找 */
  copperEnvUnbindCompiler: () => invoke<CopperEnvInfo>('copper_env_unbind_compiler'),
  /** 环境里的文档清单（教程 / 关于 Copper 都由环境提供） */
  copperEnvAssets: () => invoke<{ rel: string; bytes: number }[]>('copper_env_assets'),
  /** 读一份环境文档（只允许 docs/ 下的相对路径） */
  copperEnvReadAsset: (rel: string) => invoke<string>('copper_env_read_asset', { rel }),
  copperBuild: (file: string, outDir?: string, useSelf?: boolean) =>
    invoke<CopperBuildResult>('copper_build', {
      file,
      outDir: outDir ?? null,
      useSelf: useSelf ?? false
    })
};

/** Copper 环境解析结果（对应后端 CopperEnvInfo） */
export type CopperEnvInfo = {
  found: boolean;
  home: string;
  compiler: string;
  compiler_self: string;
  runtime: string;
  platform: string;
  source: string;
  version: string;
  /** bin/ 下备了二进制的平台，如 ['windows-x64'] */
  platforms: string[];
  /** 编译器显示名，统一 `colang 1.9.2.exe` */
  compiler_name: string;
  /** 编译器版本（文件名优先，其次 copper.json） */
  compiler_version: string;
  /** 环境带不带文档（docs/）：教程与「关于 Copper」都读这里 */
  docs: boolean;
};

export type CopperCompilerInfo = {
  path: string;
  bytes: number;
  kind: string;
  version: string;
  /** `colang 1.9.2.exe` */
  name: string;
  /** 列表里最新的那个 */
  recommended: boolean;
};

export type CopperBuildResult = {
  ok: boolean;
  exe: string;
  log: string;
  compiler: string;
  millis: number;
};
