/* 补全候选的"纯逻辑"：不碰 monaco，方便单测。
 *
 * 三条铁规矩（都是被用户骂出来的）：
 * 1. **绝不自动补括号**。以前函数补成 `名字($0)`，一按回车就多出个 `(`，
 *    看起来像语法错误，还很误导。现在一律只插名字，参数放在 labelDetail 里看。
 * 2. **什么都要能补到**：本文件变量/函数/类/字段、import 进来的、类型关键字、
 *    内置函数、老式指令、特殊变量、模板片段，一条都不能少。
 * 3. **优先级要分清**：正在用的（本文件符号）排最前，其次类型/关键字，
 *    再是内置，最后才是模板片段。同档里"前缀命中"的排前面。
 */

import type { Analysis } from './analyze';
import type { CursorContext } from './context';
import { BUILTIN_METHODS, INSTRUCTIONS, KEYWORDS, SNIPPETS, SPECIAL_VARS, TYPE_WORDS } from './spec';
import { builtinList } from './builtins';
import { isNamespace, stdlibFunctionsOf } from './stdlib';

export type CompletionKind =
  | 'variable' | 'function' | 'class' | 'method' | 'field'
  | 'keyword' | 'type' | 'constant' | 'snippet' | 'value';

export type Completion = {
  label: string;
  kind: CompletionKind;
  /** 真正插进编辑器的文本。除了模板片段，都等于 label */
  insertText: string;
  /** 列表右侧的灰色小字（一般是签名） */
  labelDetail: string;
  detail: string;
  doc: string;
  /** Monaco 用它排序：档位 + 前缀是否命中 + 名字 */
  sortText: string;
};

export type PluginContrib = {
  snippets?: { prefix: string; body: string; description?: string }[];
  keywords?: { label: string; detail?: string; insert?: string }[];
};

export type CompletionInput = {
  /** 已经打出来的词（前缀），用来排序和过滤 */
  word: string;
  analysis: Analysis;
  /** 光标语义（context.ts 统一算的：成员 / 起名字 / 字符串 / 注释 / 代码） */
  context: CursorContext;
  /** 当前作用域里正在用的变量（最近的循环变量排最前），由 smartComplete 算好 */
  scopeVars?: string[];
  /** 光标所在位置：语句开头 / 表达式中间。表达式里不给控制流关键字 */
  position?: 'statement' | 'expression';
  /** 光标所在行号：只把**光标之前**声明过的变量放进候选。
   *  后面才声明的还没轮到用，列出来既没用又要多算一遍排序。 */
  maxLine?: number;
  plugins?: PluginContrib;
  /** `import cogl as g` 的别名表（别名 → 库名），成员补全靠它认出 `g.` */
  aliases?: Record<string, string>;
};

/** 从源码里扫出 `import 库 as 别名`；只认真正的库名，普通模块不管 */
export function collectAliases(text: string): Record<string, string> {
  const out: Record<string, string> = {};
  const re = /^[\t ]*import[\t ]+([A-Za-z_]\w*)[\t ]+as[\t ]+([A-Za-z_\u4e00-\u9fa5]\w*)/gm;
  let m: RegExpExecArray | null;
  while ((m = re.exec(text)) !== null) {
    if (isNamespace(m[1])) out[m[2]] = m[1];
  }
  return out;
}

const BUILTINS = builtinList();

/** 档位：数字越小越靠前 */
const TIER = {
  member: 0,
  /** 当前作用域正在用的变量（尤其 for 循环变量）：压过其它一切 */
  scope: 0,
  /** 当前作用域里的变量（含 for 循环变量）：永远排最前面。
   *  以前 special 也是 1，于是打一个字母就冒出 ans / __last_* 一堆特殊变量，
   *  把真正的 i、n 挤到后面，还容易被回车选中。 */
  local: 1,
  type: 2,
  keyword: 3,
  builtin: 4,
  instruction: 5,
  /** 特殊变量（ans / __last_*）不常用，降到关键字和内建之后，别抢位 */
  special: 6,
  plugin: 7,
  /** 模板片段永远垫底：它们是一整段骨架，绝不能被默认选中 */
  snippet: 9
} as const;

/** 前缀命中排前面 */
function sortKey(tier: number, label: string, word: string): string {
  const hit = word && label.toLowerCase().startsWith(word.toLowerCase()) ? '0' : '1';
  return `${tier}${hit}${label.toLowerCase()}`;
}

function paramsOf(p: { name: string }[]): string {
  return p.map((x) => x.name).join(', ');
}

function fieldsOf(a: Analysis, cls: string): { name: string; type: string | null }[] {
  const c = a.classes.find((x) => x.name === cls);
  if (!c) return [];
  const base = c.base ? fieldsOf(a, c.base) : [];
  const own = c.fields.map((f) => ({ name: f.name, type: f.type }));
  const out = [...base];
  for (const f of own) {
    const at = out.findIndex((x) => x.name === f.name);
    if (at >= 0) out[at] = f;
    else out.push(f);
  }
  return out;
}

function methodsOf(a: Analysis, cls: string): { name: string; params: { name: string }[]; retType: string | null }[] {
  const c = a.classes.find((x) => x.name === cls);
  if (!c) return [];
  const base = c.base ? methodsOf(a, c.base) : [];
  const own = c.methods.map((m) => ({ name: m.name, params: m.params, retType: m.retType }));
  const out = [...base];
  for (const m of own) {
    const at = out.findIndex((x) => x.name === m.name);
    if (at >= 0) out[at] = m;
    else out.push(m);
  }
  return out;
}

/** 控制流关键字：正在打一个词 / 在表达式里时不给，免得打 `s` 冒出个 `if` */
const CONTROL_WORDS = new Set([
  'if', 'elif', 'else', 'for', 'while', 'return', 'break', 'continue',
  'import', 'class', 'try', 'catch', 'finally', 'throw', 'fn', 'function', 'func', 'new', 'super'
]);

/** 光标在语句开头还是表达式里。抽成纯函数是为了能单测。 */
export function completionPosition(lineBefore: string, word: string): 'statement' | 'expression' {
  if (word.length > 0) {
    const before = lineBefore.slice(0, Math.max(0, lineBefore.length - word.length)).trimEnd();
    return before ? 'expression' : 'statement';
  }
  const t = lineBefore.trimEnd();
  if (!t) return 'statement';
  if (/[=+\-*/%,(\[{\?:]$/.test(t)) return 'expression';
  if (/\b(print|return|if|elif|while|for|in|and|or|not)\s/i.test(t)) return 'expression';
  return 'statement';
}

export function buildCompletions(input: CompletionInput): Completion[] {
  const { analysis: a, word } = input;
  const out: Completion[] = [];
  const seen = new Set<string>();
  const scope = new Set(input.scopeVars ?? []);
  const expression = input.position === 'expression' || word.length > 0;
  const lowWord = word.toLowerCase();
  const keepControl = (k: string): boolean =>
    !expression || (word.length > 0 && k.toLowerCase().startsWith(lowWord));

  const push = (
    label: string, kind: CompletionKind, tier: number,
    detail: string, doc: string, labelDetail = '', insertText?: string
  ): void => {
    if (seen.has(label)) return;
    seen.add(label);
    out.push({
      label, kind,
      // 只有片段会带模板；其余一律只插名字（不自动加括号）
      insertText: insertText ?? label,
      labelDetail,
      detail,
      doc,
      sortText: sortKey(tier, label, word)
    });
  };

  /* ── 成员补全：p. / self.（目标和类型由 context 统一给出） ── */
  if (input.context.kind === 'member') {
    const target = input.context.object;
    const cls = input.context.cls;
    /* 别名先还原成真库名：`import cogl as g` 之后写 `g.` 也得有东西补 */
    const nsName = isNamespace(target) ? target : (input.aliases?.[target] ?? '');
    /* `os.` / `data.` 这种标准库前缀：只列这个库的函数，
     * 不要混进 str/list 的方法（`os.push()` 看着就离谱）。 */
    if (nsName) {
      const prefix = `${nsName}.`;
      let any = false;
      for (const b of BUILTINS) {
        if (!b.name.startsWith(prefix)) continue;
        any = true;
        push(b.name.slice(prefix.length), 'function', TIER.member, b.sig, b.doc,
          b.sig.slice(b.name.length) || '()');
      }
      /* cogl / cogame2 / cogame3 这类「只在桌面版跑」的库没有 TS 侧实现，
       * 词表在 NAMESPACES 里，这里按词表补，不然打完点什么都没有。 */
      if (!any) {
        for (const f of stdlibFunctionsOf(nsName)) {
          push(f, 'function', TIER.member, `${prefix}${f}(…)`, `\`${prefix}${f}\` · ${nsName} 库（桌面版）`, '()');
        }
      }
      return out;
    }
    if (cls) {
      for (const f of fieldsOf(a, cls)) {
        push(f.name, 'field', TIER.member, `${cls}.${f.name}${f.type ? ` · ${f.type}` : ''}`,
          `字段 \`${f.name}\`${f.type ? `，类型 ${f.type}` : ''}`);
      }
      for (const m of methodsOf(a, cls)) {
        push(m.name, 'method', TIER.member + 1 < TIER.local ? TIER.member : TIER.local,
          `${cls}.${m.name}(${paramsOf(m.params)})`,
          `方法 \`${m.name}(${paramsOf(m.params)})\`${m.retType ? ` → ${m.retType}` : ''}`,
          `(${paramsOf(m.params)})`);
      }
    }
    /* 内建方法：基本类型（str/list/dict/ptr）只给对应那几类，免得 `.` 之后
     * 一下子甩出三四十条不相干的方法；类实例则全列出来（排在自身方法后面），
     * 因为它可能被当成参数传给内建函数。 */
    const wantOwners = cls ? null : ownersFor(input.context.type);
    for (const m of BUILTIN_METHODS) {
      if (wantOwners && !wantOwners.has(m.owner)) continue;
      push(m.name, 'method', TIER.builtin, `${m.owner}.${m.name}()`, m.desc, '()');
    }
    return out;
  }

  /* ── 本文件符号 ──
   * 当前作用域里正在用的变量（尤其 for 循环变量）单独降一档，
   * 这样「for s in 成绩」下面打 s，第一个候选一定是 s，不会是 if 或某个内建函数。 */
  for (const v of a.vars) {
    /* 光标之后才声明的变量先不列（除非它其实是函数参数/全局，行号本来就在前面） */
    if (input.maxLine != null && v.line > input.maxLine) continue;
    push(v.name, 'variable', scope.has(v.name) ? TIER.scope : TIER.local,
      v.cls ? v.cls : v.type,
      `变量 \`${v.name}\`${v.cls ? `，类型 ${v.cls}` : `，类型 ${v.type}`}（第 ${v.line} 行）`);
  }
  for (const f of a.funcs) {
    if (f.owner) continue; // 方法不在这里列，走 `对象.`
    push(f.name, 'function', scope.has(f.name) ? TIER.scope : TIER.local,
      `${f.name}(${paramsOf(f.params)})${f.retType ? ` → ${f.retType}` : ''}`,
      `函数 \`${f.name}(${paramsOf(f.params)})\`${f.retType ? ` → ${f.retType}` : ''}（第 ${f.line} 行）`,
      `(${paramsOf(f.params)})`);
  }
  for (const c of a.classes) {
    push(c.name, 'class', TIER.type,
      `class ${c.name}${c.base ? ` : ${c.base}` : ''}`,
      `类 \`${c.name}\`（第 ${c.line} 行）；用 new ${c.name}() 创建实例`);
  }
  for (const sv of SPECIAL_VARS) {
    push(sv.name, 'constant', TIER.special, '特殊变量', `特殊变量 \`${sv.name}\`：${sv.desc}`);
  }

  /* ── 类型与关键字 ── */
  for (const t of TYPE_WORDS) {
    push(t, 'type', TIER.type, '类型', `类型 \`${t}\``);
  }
  for (const k of KEYWORDS) {
    if (!keepControl(k)) continue;
    push(k, 'keyword', TIER.keyword, '关键字', `关键字 \`${k}\``);
  }

  /* ── 内置函数 ── */
  for (const b of BUILTINS) {
    push(b.name, 'function', TIER.builtin, b.sig, b.doc, b.sig.slice(b.name.length) || '()');
  }

  /* ── 老式指令（写文件 / 调试 这类）：只在语句位置给 ── */
  if (!expression) for (const ins of INSTRUCTIONS) {
    const first = ins.name.split(' ')[0];
    if (!first) continue;
    push(first, 'keyword', TIER.instruction, ins.args,
      `${ins.desc}${ins.result ? `\n\n结果写入 \`${ins.result}\`` : ''}`);
  }

  /* ── 插件贡献 ── */
  for (const kw of input.plugins?.keywords ?? []) {
    push(kw.label, 'function', TIER.plugin, kw.detail ?? '', kw.detail ?? kw.label);
  }

  /* ── 模板片段放最后：它们是"整套骨架"，只有主动选才该生效 ── */
  for (const sn of input.plugins?.snippets ?? []) {
    push(sn.prefix, 'snippet', TIER.snippet, `片段 · ${sn.description ?? sn.prefix}`,
      sn.description ?? sn.prefix, '', sn.body);
  }
  for (const sn of SNIPPETS) {
    // 和关键字同名（function / class / while）时加个后缀，
    // 免得列表里两条一模一样的名字：一条只插名字，一条插整套模板
    const label = seen.has(sn.label) ? `${sn.label}（模板）` : sn.label;
    push(label, 'snippet', TIER.snippet, sn.detail, sn.detail, '', sn.body);
  }

  return out;
}

/** 模板片段（整段骨架）至少要打这么长的前缀才放进候选。
 *  打 `i` / `if` 时列表里只有变量和关键字，回车绝不会变成一整段 if else。 */
export const SNIPPET_MIN_WORD = 3;

/** 按已输入的前缀筛掉模板片段。抽成纯函数是为了能被测试盯住：
 *  以前这个判断散在 Monaco provider 里，改坏了没人发现。 */
export function visibleCompletions(items: Completion[], word: string): Completion[] {
  return word.length >= SNIPPET_MIN_WORD ? items : items.filter((it) => it.kind !== 'snippet');
}

/** 一次补全最多交这么多条给 Monaco。
 *  候选上千条时，Monaco 渲染列表 + 我们建对象才是真正的开销；
 *  排在后面的本来就很少被翻到，砍掉不影响使用，还能让列表秒开。 */
export const MAX_SUGGESTIONS = 450;

export function capCompletions(items: Completion[], max = MAX_SUGGESTIONS): Completion[] {
  return items.length <= max ? items : items.slice(0, max);
}

/** 变量属于哪个"内建类型家族"，用来过滤内建方法 */
/** 变量属于哪个"内建类型家族"，用来过滤内建方法（类型由 context 推断好传进来） */
function ownersFor(t: string | null): Set<string> {
  if (t === 'str') return new Set(['str']);
  if (t === 'list') return new Set(['list']);
  if (t === 'dict') return new Set(['dict']);
  if (t === 'ptr') return new Set(['ptr']);
  // 类型不明（var / 参数 / 猜不出来）：全都列，别让人补不到
  return new Set(['str', 'list', 'dict', 'ptr']);
}
