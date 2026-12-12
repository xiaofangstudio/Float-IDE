/* CW Script 语法层：缩进定块 + 行式语句 + Pratt 表达式 → AST。
 *
 * 与 0.1.0 的差别（也是这次重写的目的）：
 * - 所有指令参数都是表达式：`for i in range(n)` 的 n 可以是变量、`range(n-1)`、`range(a*2)`
 * - 循环变量可以是任意名字，且真正进入作用域（嵌套循环各用各的）
 * - 函数支持多参数、默认值、返回值，可在表达式里调用
 * - 新增 class / new / self / 成员访问 / 继承
 * - 解析错误不再中断整个文件：逐行恢复并产出诊断，交给编辑器打波浪线
 */

import {
  withBodySpan,
  type Diagnostic, type Expr, type IfBranch, type Param, type Program, type Span,
  type Stmt, type Target, type TypeName, type AssignOp, type FieldDecl
} from './ast';
import { codePart, describeTok, LexError, stripBlockComments, tokenizeLine, type Token } from './token';
import { LIMITS } from './limits';
import { isNamespace, isStdlibFn } from './stdlib';

const TYPE_WORDS = new Set<string>(['int', 'float', 'str', 'bool', 'list', 'dict', 'ptr', 'addr', 'var']);
const FUNC_WORDS = new Set(['function', 'Function', 'fn', 'func', 'f']);
const FUNC_MODIFIERS = new Set(['bool', 'repo', 'int', 'float', 'str', 'void', 'list', 'dict', 'ptr', 'addr']);
const ASSIGN_OPS = new Set(['=', '+=', '-=', '*=', '/=', '%=', '**=']);
/** 汇编式算术命令词：`c = add a b` 和 `c = a + b` 完全等价 */
const MATH_CMD: Record<string, string> = { add: '+', sub: '-', mul: '*', div: '/', mod: '%' };
/** 这些内置函数支持汇编式传参（空格分隔）：`writefile "a.txt" "内容"`。
 * 只放新加的文件/网络函数——老函数不动，零回退风险；now 没参数，用 now() 调。
 * 中文名是早期实现的兼容别名，一并认。 */
const LOOSE_ARG_BUILTINS = new Set([
  'readfile', 'writefile', 'appendfile', 'hasfile', 'fetch', 'post',
  'chdir', 'listdir', 'makedir', 'removedir', 'removefile', 'renamefile', 'getenv', 'pathjoin', 'runcmd',
  '读文件', '写文件', '加文件', '有文件', '取网页', '发网页'
]);

class ParseError extends Error {
  constructor(message: string, public tok: Token, public code = 'parse') {
    super(message);
    this.name = 'ParseError';
  }
}

/* ───────────────────────────── 表达式解析 ───────────────────────────── */

const PREC: Record<string, number> = {
  '||': 10, '&&': 15, '|': 20, '^': 25, '&': 30,
  '==': 35, '!=': 35, '===': 35, '!==': 35,
  '<': 40, '>': 40, '<=': 40, '>=': 40,
  '<<': 45, '>>': 45,
  '+': 50, '-': 50,
  '*': 60, '/': 60, '%': 60, '//': 60,
  '**': 70
};

const EOF: Token = { k: 'eof', v: '', line: 0, col: 0, endCol: 0 };

/* 畸形输入的护栏（和 Rust 内核 parser.rs 的 MAX_EXPR_DEPTH 对齐）。
 * 几千层括号 / 几千项加法会把 JS 栈打穿，抛出来的是 "Maximum call stack size exceeded"，
 * 用户看不懂，编辑器也可能当场卡住。宁可明确说"太深了，拆开写"。 */
/* 与 Rust parser.rs 的 MAX_EXPR_DEPTH 保持一致：同一份代码两边该不该报错必须一样。
 * V8 的栈比 Rust debug 的默认栈宽松得多（实测 200 层才爆），64 层留着余量很安全。 */
const MAX_EXPR_DEPTH = Number.MAX_SAFE_INTEGER;
/* 必须大于 MAX_EXPR_DEPTH：括号每下一层也会经过 parseUnary，
 * 设小了会先报「一元运算符太多」，把真正的「括号嵌套太深」盖掉。 */
const MAX_UNARY_DEPTH = Number.MAX_SAFE_INTEGER;

/* 长运算符链（与 Rust fold_chain 同一套规则）：
 * 超过 BALANCE_OVER 且全是结合律运算符 → 平衡折叠，树深从 n 降到 log₂n，
 * analyze / codegen 递归遍历不会爆栈；混杂运算符的长链没法平衡，超过 MAX_CHAIN 直接报错。 */
const BALANCE_OVER = 16;
const MAX_CHAIN = Number.MAX_SAFE_INTEGER;
const ASSOCIATIVE = new Set(['+', '*', '&', '|', '^', '&&', '||']);

const startOf = (e: Expr): Token => ({ k: 'ident', v: '', line: e.line, col: e.col, endCol: e.col });
const endOf = (e: Expr): Token => ({ k: 'ident', v: '', line: e.endLine, col: e.endCol, endCol: e.endCol });

class ExprParser {
  pos = 0;
  /** 表达式递归深度（括号 / 调用 / 列表）；超限明确报错，别让栈溢出去糊脸 */
  depth = 0;
  unaryDepth = 0;
  constructor(public toks: Token[], public file: string) {}

  get cur(): Token { return this.toks[this.pos] ?? EOF; }
  peek(off = 0): Token { return this.toks[Math.min(this.pos + off, this.toks.length - 1)] ?? EOF; }
  at(v: string): boolean { return this.cur.v === v && this.cur.k !== 'eof'; }
  atEnd(): boolean { return this.cur.k === 'eof'; }
  eat(): Token { return this.toks[this.pos++]; }

  expect(v: string, what = v): Token {
    if (!this.at(v)) throw new ParseError(`这里应该是「${what}」，实际是${describeTok(this.cur)}`, this.cur, 'expect');
    return this.eat();
  }

  span(start: Token, end?: Token): Span {
    const e = end ?? start;
    return { file: this.file, line: start.line, col: start.col, endLine: e.line, endCol: e.endCol };
  }

  parseAll(): Expr {
    const e = this.parseExpr(0);
    if (!this.atEnd()) throw new ParseError(`表达式后面多了${describeTok(this.cur)}`, this.cur, 'trailing');
    return e;
  }

  /** 逗号分隔的表达式列表，用于 print / return 这种「参数可以裸写」的场合 */
  parseAllList(): Expr[] {
    if (this.atEnd()) return [];
    const out: Expr[] = [this.parseExpr(0)];
    while (this.at(',')) { this.eat(); out.push(this.parseExpr(0)); }
    return out;
  }

  parseExpr(minPrec: number): Expr {
    this.depth += 1;
    if (this.depth > MAX_EXPR_DEPTH) {
      this.depth -= 1;
      throw new ParseError(
        `表达式嵌套太深（超过 ${MAX_EXPR_DEPTH} 层）停下来了。拆成几个变量或几行会更清楚`,
        this.cur,
        'depth'
      );
    }
    try {
      let left = this.parseUnary();
      const chain: { op: string; right: Expr }[] = [];
      for (;;) {
        const t = this.cur;
        /* `a mod b`：mod 只在中缀位置当取余用。
         * 这样 `mod(a, b)` 函数和汇编式 `mod a b` 都还是原来的意思，不会被抢。 */
        const isModWord = t.k === 'ident' && t.v === 'mod';
        if (!isModWord && (t.k !== 'op' || !(t.v in PREC))) break;
        const opText = isModWord ? '%' : t.v;
        const prec = PREC[opText];
        if (prec < minPrec) break;
        this.eat();
        const right = opText === '**' ? this.parseExpr(prec) : this.parseExpr(prec + 1);
        chain.push({ op: opText, right });
      }
      if (chain.length) left = this.foldChain(left, chain);
      // 三元：条件 ? 这个 : 那个（优先级最低、右结合；只在最外层认，
      // 免得把字典里的冒号吃掉）
      if (minPrec === 0 && this.at('?')) {
        this.eat();
        const a = this.parseExpr(0);
        this.expect(':', '三元的冒号 :（写法是 条件 ? 这个 : 那个）');
        const b = this.parseExpr(0);
        left = { k: 'ternary', cond: left, a, b, ...this.span(startOf(left), endOf(b)) };
      }
      return left;
    } finally {
      this.depth -= 1;
    }
  }

  /** 折叠左结合链。规则与 Rust `fold_chain` 完全一致：
   *  - 普通长度：按左结合叠成左深树（保持原语义）
   *  - 很长且全是同一个结合律运算符（+ * & | ^ && ||）：改成平衡树，
   *    深度从 n 降到 log₂n，几万项拼接也不会把递归遍历的栈打穿
   *  - 很长但混着 - / 这类非结合运算符：没法平衡化，明确报错而不是硬撑 */
  private foldChain(left: Expr, chain: { op: string; right: Expr }[]): Expr {
    const first = chain[0].op;
    const sameOp = chain.every((c) => c.op === first);
    const associative = sameOp && ASSOCIATIVE.has(first);
    if (chain.length > MAX_CHAIN && !associative) {
      throw new ParseError(
        `这一行的算式太长（超过 ${MAX_CHAIN} 个运算符，而且混了加减乘除）停下来了。` +
        `拆成几行，或者用列表 + join 拼`,
        this.cur,
        'chain'
      );
    }
    const bin = (a: Expr, b: Expr, op: string): Expr =>
      ({ k: 'bin', op, a, b, ...this.span(startOf(a), endOf(b)) });

    if (chain.length > BALANCE_OVER && associative) {
      const items = [left, ...chain.map((c) => c.right)];
      const build = (lo: number, hi: number): Expr => {
        if (lo === hi) return items[lo];
        const mid = (lo + hi) >> 1;
        return bin(build(lo, mid), build(mid + 1, hi), first);
      };
      return build(0, items.length - 1);
    }
    let acc = left;
    for (const c of chain) acc = bin(acc, c.right, c.op);
    return acc;
  }

  parseUnary(): Expr {
    this.unaryDepth += 1;
    if (this.unaryDepth > MAX_UNARY_DEPTH) {
      this.unaryDepth -= 1;
      throw new ParseError(
        `连续的一元运算符太多了（超过 ${MAX_UNARY_DEPTH} 个）——这种写法几乎肯定是笔误`,
        this.cur,
        'unary'
      );
    }
    try {
      const t = this.cur;
      /* `**pp`：词法上 ** 是幂运算符，但幂运算不可能出现在操作数位置，
       * 所以前缀位上的 ** 就是"解两次引用"。这样 `**pp` 和 `*(*pp)` 是同一个 AST。 */
      if (t.k === 'op' && t.v === '**') {
        this.eat();
        const a = this.parseUnary();
        const inner: Expr = { k: 'un', op: '*', a, ...this.span(t, endOf(a)) };
        return { k: 'un', op: '*', a: inner, ...this.span(t, endOf(a)) };
      }
      if (t.k === 'op' && (t.v === '-' || t.v === '+' || t.v === '!' || t.v === '~' || t.v === '&' || t.v === '*')) {
        this.eat();
        const a = this.parseUnary();
        // &x 取地址、*p 解引用：复用 un 节点，不新增语法形状，AST 消费方全都不用改
        return { k: 'un', op: t.v, a, ...this.span(t, endOf(a)) };
      }
      return this.parsePostfix(this.parsePrimary());
    } finally {
      this.unaryDepth -= 1;
    }
  }

  /** 下一个 token 能不能当一个操作数 */
  private operandAhead(): boolean {
    const t = this.cur;
    if (!t) return false;
    if (t.k === 'num' || t.k === 'str' || t.k === 'ident' || t.k === 'kw') return true;
    if (t.k === 'punc') return t.v === '(' || t.v === '[' || t.v === '{';
    // 加减号留给外层运算符，否则 add a b + 10 会被吃成 add(a, b, +10)
    if (t.k === 'op') return t.v === '!' || t.v === '~';
    return false;
  }

  /** `add a b [c d …]`：空格分隔、左结合 */
  private parseMathChain(op: string, start: Token): Expr {
    let acc: Expr | null = null;
    let n = 0;
    while (this.operandAhead()) {
      const e = this.parseUnary();
      acc = acc ? { k: 'bin', op, a: acc, b: e, ...this.span(start, endOf(e)) } : e;
      n++;
    }
    if (n < 2) {
      throw new ParseError('add / sub / mul / div / mod 后面至少要两个数，例如 add a b', start, 'math');
    }
    return acc as Expr;
  }

  /** 汇编式传参：空格分隔（顺带也认逗号），任意多个。`写文件 "a.txt" "内容"`。 */
  private parseLooseArgs(): Expr[] {
    const out: Expr[] = [];
    for (;;) {
      if (this.at(',')) { this.eat(); continue; }
      if (!this.operandAhead()) break;
      out.push(this.parseExpr(0));
    }
    return out;
  }

  parsePrimary(): Expr {
    const t = this.cur;

    if (t.k === 'num') {
      this.eat();
      return { k: 'num', v: t.num ?? 0, ...this.span(t) };
    }
    if (t.k === 'str') {
      this.eat();
      return this.stringNode(t);
    }
    if (t.k === 'kw' && t.v === 'new') {
      this.eat();
      const nameTok = this.cur;
      if (nameTok.k !== 'ident') throw new ParseError('new 后面要跟类名', nameTok, 'new');
      this.eat();
      const args = this.at('(') ? this.parseArgs() : [];
      const last = args.length ? endOf(args[args.length - 1]) : nameTok;
      return { k: 'new', cls: nameTok.v, args, ...this.span(nameTok, last) };
    }
    if (t.k === 'kw' && t.v === 'super') {
      this.eat();
      return { k: 'var', name: 'super', ...this.span(t) };
    }
    // 内联函数：fn(参数) return 表达式 —— 函数当值用，捕获定义处的变量
    if ((t.k === 'kw' && t.v === 'fn') || (t.k === 'ident' && t.v === 'lambda')) {
      if (this.peek(1).v === '(') return this.parseLambda();
    }
    if (t.k === 'ident') {
      this.eat();
      // f"…"：Python 风格 f-string 前缀。f 后面紧跟字符串时直接当插值文本，
      // 与 "…{表达式}…" 等价（f 本身没有别的合法语义，不会误伤）。
      if (t.v === 'f') {
        const nx = this.cur;
        if (nx && nx.k === 'str') {
          this.eat();
          return this.stringNode(nx);
        }
      }
      // f{项, 项, …}：逗号拼接字面量。不带引号的项当表达式，每项自动转显示文本，
      // 不用手写 str()；字符串里的空格原样保留，项之间的空格由词法层忽略。
      // 实现上包一层 str() 再用 + 折叠，AST 不加新节点，VM / AOT / 调试器自动支持。
      if (t.v === 'f' && this.at('{')) {
        this.eat();
        const parts: Expr[] = [];
        while (!this.at('}')) {
          const item = this.parseExpr(0);
          parts.push({
            k: 'call',
            callee: { k: 'var', name: 'str', ...this.span(t) },
            args: [item],
            ...this.span(t)
          });
          if (this.at(',')) { this.eat(); if (this.at('}')) break; continue; }
          break;
        }
        const close = this.expect('}', 'f{…} 的右花括号 }');
        if (!parts.length) return { k: 'str', v: '', ...this.span(t, close) };
        return parts.reduce((acc, cur) => ({
          k: 'bin', op: '+', a: acc, b: cur, ...this.span(t, close)
        }) as Expr);
      }
      if (t.v === 'true' || t.v === 'false') return { k: 'bool', v: t.v === 'true', ...this.span(t) };
      if (t.v === 'null') return { k: 'null', ...this.span(t) };
      if (t.v === 'nil' || t.v === 'none') {
        throw new ParseError(`Copper 只有 null，没有 ${t.v}（旧写法已取消）。把 ${t.v} 换成 null`, t, 'value');
      }
      if (t.v === 'self' || t.v === 'this') return { k: 'self', ...this.span(t) };
      // 汇编式算术：`c = add a b`、`sub a b c`（空格分隔，任意多个数）；
      // 带括号的 add(a, b) 仍然走普通函数调用
      const mop = MATH_CMD[t.v];
      if (mop && !this.at('(') && this.operandAhead()) return this.parseMathChain(mop, t);
      // 文件/网络内置函数的汇编式传参：`x = 取网页 "url"`、`写文件 "a.txt" "内容"`
      if (LOOSE_ARG_BUILTINS.has(t.v) && !this.at('(') && this.operandAhead()) {
        const args = this.parseLooseArgs();
        return { k: 'call', callee: { k: 'var', name: t.v, ...this.span(t) }, args, ...this.span(t) };
      }
      return { k: 'var', name: t.v, ...this.span(t) };
    }
    if (t.k === 'punc' && t.v === '(') {
      this.eat();
      const e = this.parseExpr(0);
      const close = this.expect(')', '右括号 )');
      return { ...e, ...this.span(startOf(e), close) };
    }
    if (t.k === 'punc' && t.v === '[') {
      this.eat();
      const items: Expr[] = [];
      if (!this.at(']')) {
        for (;;) {
          items.push(this.parseExpr(0));
          if (this.at(',')) { this.eat(); if (this.at(']')) break; continue; }
          break;
        }
      }
      const close = this.expect(']', '列表结束 ]');
      return { k: 'list', items, ...this.span(t, close) };
    }
    if (t.k === 'punc' && t.v === '{') {
      this.eat();
      const entries: { key: Expr; val: Expr }[] = [];
      if (!this.at('}')) {
        for (;;) {
          const kt = this.cur;
          let key: Expr;
          if (kt.k === 'ident' && this.peek(1).v === ':') {
            this.eat();
            key = { k: 'str', v: kt.v, ...this.span(kt) };
          } else {
            key = this.parseExpr(0);
          }
          this.expect(':', '字典的冒号 :');
          entries.push({ key, val: this.parseExpr(0) });
          if (this.at(',')) { this.eat(); if (this.at('}')) break; continue; }
          break;
        }
      }
      const close = this.expect('}', '字典结束 }');
      return { k: 'dict', entries, ...this.span(t, close) };
    }
    // 报错要"说人话"：不光说该有什么，还说要怎么改
    if (t.k === 'eof') {
      throw new ParseError('这行还没写完：少了一个值，可能是括号没关、或者漏了右半边', t, 'value');
    }
    throw new ParseError(
      `这里应该填一个值（数字、字符串、变量都行），现在是${describeTok(t)}`, t, 'value'
    );
  }

  /** 字符串字面量 → 支持 {变量/表达式} 插值，编译成字符串拼接 */
  stringNode(t: Token): Expr {
    const text = t.v;
    if (!text.includes('{') && !text.includes('\\{')) {
      return { k: 'str', v: text.replace(/\\}/g, '}'), ...this.span(t) };
    }

    const parts: Expr[] = [];
    let buf = '';
    let i = 0;
    const pushStr = (): void => {
      if (buf) { parts.push({ k: 'str', v: buf, ...this.span(t) }); buf = ''; }
    };

    while (i < text.length) {
      const c = text[i];
      if (c === '\\' && (text[i + 1] === '{' || text[i + 1] === '}')) { buf += text[i + 1]; i += 2; continue; }
      if (c !== '{') { buf += c; i++; continue; }

      const close = findInterpClose(text, i + 1);
      if (close < 0) { buf += c; i++; continue; }
      const inner = text.slice(i + 1, close).trim();
      if (!inner) { buf += '{}'; i = close + 1; continue; }

      pushStr();
      try {
        const toks = tokenizeLine(inner, t.line, t.col + i + 1);
        const sub = new ExprParser(toks, this.file);
        parts.push(sub.parseAll());
      } catch {
        // 插值里写错了（或者这里根本不是插值，而是一段带花括号的普通文本）：
        // 原样当文本留着，别把「字符串没有结束引号」这种假错报出去。
        buf += text.slice(i, close + 1);
      }
      i = close + 1;
    }
    pushStr();

    if (parts.length === 1) return parts[0];
    return parts.reduce((acc, cur) => ({ k: 'bin', op: '+', a: acc, b: cur, ...this.span(t) }) as Expr);
  }

  parseArgs(): Expr[] {
    this.expect('(', '左括号 (');
    const args: Expr[] = [];
    if (!this.at(')')) {
      for (;;) {
        args.push(this.parseExpr(0));
        if (this.at(',')) { this.eat(); if (this.at(')')) break; continue; }
        break;
      }
    }
    this.expect(')', '右括号 )');
    return args;
  }

  /** 内联函数：fn(参数, …) return 表达式。
   *  函数当值用：能赋给变量、当参数传给 data.filter 这类高阶函数，
   *  捕获定义处的变量（闭包）。表达式形式只有一个 return，要复杂逻辑就写 function。 */
  parseLambda(): Expr {
    const start = this.cur;
    this.eat(); // fn / lambda
    this.expect('(', '内联函数要写成 fn(参数) return 表达式');
    const params: Param[] = [];
    if (!this.at(')')) {
      for (;;) {
        const pt = this.cur;
        if (pt.k !== 'ident' && !(pt.k === 'kw' && FUNC_WORDS.has(pt.v))) {
          throw new ParseError('内联函数的参数要是名字', pt, 'lambda');
        }
        this.eat();
        let def: Expr | null = null;
        if (this.at('=')) { this.eat(); def = this.parseExpr(0); }
        params.push({ name: pt.v, type: null, def, line: pt.line, col: pt.col });
        if (this.at(',')) { this.eat(); if (this.at(')')) break; continue; }
        break;
      }
    }
    this.expect(')', '内联函数参数列表要闭合');
    if (!this.at('return')) {
      throw new ParseError('内联函数要写成 fn(参数) return 表达式——比如 fn(s) return s["分"] >= 80', this.cur, 'lambda');
    }
    this.eat();
    const body = this.parseExpr(0);
    const end = endOf(body);
    return { k: 'lambda', params, body, ...this.span(start, end) };
  }

  parsePostfix(base: Expr): Expr {
    let e = base;
    for (;;) {
      if (this.at('.')) {
        this.eat();
        const nameTok = this.cur;
        if (nameTok.k !== 'ident') throw new ParseError('「.」后面要跟成员名', nameTok, 'member');
        this.eat();
        /* 标准库命名空间：`os.readfile(x)` 收敛成内建名 "os.readfile"（与 Rust 内核同一规则）。
         * 但解析期不知道 `data` 是标准库还是用户自己的变量——`str data = "a,b"` 之后
         * 写 `data.split(",")` 是字符串方法，不是命名空间调用。所以名字对不上函数时
         * 不在这里判错，退回普通成员调用，交给运行期按实际值分派。 */
        if (e.k === 'var' && isNamespace(e.name)) {
          const full = `${e.name}.${nameTok.v}`;
          if (isStdlibFn(full)) {
            e = { k: 'var', name: full, ...this.span(startOf(e), nameTok) };
            continue;
          }
        }
        e = { k: 'member', obj: e, name: nameTok.v, ...this.span(startOf(e), nameTok) };
        continue;
      }
      if (this.at('[')) {
        this.eat();
        // 切片：xs[1:3] / s[:2] / xs[2:]——含头不含尾，负数从末尾数
        let from: Expr | null = null;
        let to: Expr | null = null;
        let isSlice = false;
        if (!this.at(':') && !this.at(']')) from = this.parseExpr(0);
        if (this.at(':')) {
          isSlice = true;
          this.eat();
          if (!this.at(']')) to = this.parseExpr(0);
        } else if (!from) {
          throw new ParseError('下标里要有一个值', this.cur, 'idx');
        }
        const close = this.expect(']', '下标结束 ]');
        e = isSlice
          ? { k: 'slice', obj: e, from, to, ...this.span(startOf(e), close) }
          : { k: 'idx', obj: e, index: from as Expr, ...this.span(startOf(e), close) };
        continue;
      }
      if (this.at('(')) {
        const args = this.parseArgs();
        const last = args.length ? endOf(args[args.length - 1]) : this.toks[this.pos - 1];
        const span = this.span(startOf(e), last);
        /* 指针新写法：全是词，没有 & * 那些符号。
         *   addr(x)      取变量地址
         *   addr(xs, i)  取列表第 i 格的地址
         *   read(p)      读地址里的值
         * 解析期就改写成原有的取地址/解引用节点，三个引擎不用各写一份。 */
        if (e.k === 'var' && args.length === 1 && e.name === 'addr') {
          e = { k: 'un', op: '&', a: args[0], ...span };
          continue;
        }
        if (e.k === 'var' && args.length === 2 && e.name === 'addr') {
          e = { k: 'un', op: '&', a: { k: 'idx', obj: args[0], index: args[1], ...span }, ...span };
          continue;
        }
        if (e.k === 'var' && args.length === 1 && e.name === 'read') {
          e = { k: 'un', op: '*', a: args[0], ...span };
          continue;
        }
        e = { k: 'call', callee: e, args, ...span };
        continue;
      }
      return e;
    }
  }
}

/** 找插值 `{…}` 的配对右括号：引号里的 `}`、被 `\` 转义的都不要，
 *  内层 `{…}` 也要配对。找不到返回 -1。
 *  以前直接 indexOf('}') —— 字符串里带一段 {…} 的代码（生成 Rust 源码那种）
 *  会被从中间劈开，报出「字符串没有结束引号」这种假错误。 */
function findInterpClose(text: string, from: number): number {
  let depth = 1;
  let quote: string | null = null;
  for (let i = from; i < text.length; i++) {
    const c = text[i];
    if (quote) {
      if (c === '\\') { i++; continue; }
      if (c === quote) quote = null;
      continue;
    }
    if (c === '"' || c === "'") { quote = c; continue; }
    if (c === '{') { depth++; continue; }
    if (c === '}') {
      depth--;
      if (depth === 0) return i;
    }
  }
  return -1;
}

/** 单独解析一段表达式文本（供 IDE / 指令参数复用） */
export function parseExpression(file: string, text: string, line = 1, col = 1): Expr {
  const toks = tokenizeLine(text, line, col);
  return new ExprParser(toks, file).parseAll();
}

/* ───────────────────────────── 文件级解析 ───────────────────────────── */

type Line = {
  no: number;
  indent: number;
  /** 去掉注释、行尾块花括号之后的代码 */
  code: string;
  raw: string;
  comment: string | null;
  isComment: boolean;
  skipped: boolean;
  /** 这一行（含已并入的续行）里还有多少括号没闭合；>0 时继续吞下一行 */
  openDepth?: number;
};

/* ─────────── alias / #define 文本替换（类似 C 的 #define，但更简单） ───────────
 * 正式写法（英文）：
 *   alias 名字 = 内容
 *   #define 名字 内容
 * 兼容写法：换 名字 成 内容
 * 这一行之后所有出现「名字」的地方（整词匹配）都换成「内容」。
 * 纯文本级替换、行数不变（定义行变成空行），所以报错行号永远是用户看到的那一行。 */

type AliasError = { line: number; message: string };

const isWordChar = (c: string): boolean => /[\p{L}\p{N}_]/u.test(c);

/** 前缀必须是完整单词（aliasfoo 不算 alias 定义） */
function stripWordPrefix(s: string, word: string): string | null {
  if (!s.startsWith(word)) return null;
  const rest = s.slice(word.length);
  if (rest === '' || /^\s/.test(rest)) return rest;
  return null;
}

/** 一行是不是定义行：alias 名字 = 内容 / #define 名字 内容 / 换 名字 成 内容 */
function parseAliasDef(raw: string): { name: string; value: string } | AliasError | null {
  const s = raw.trim();

  const defineRest = stripWordPrefix(s, '#define');
  if (defineRest !== null) {
    const t = defineRest.trimStart();
    const m = /^(\S+)(?:\s+([\s\S]*))?$/.exec(t);
    const name = m?.[1] ?? '';
    const value = (m?.[2] ?? '').trim();
    if (!name) return { line: 0, message: '#define 后面要跟名字和内容，例如：#define PI 3.14' };
    if (!value) return { line: 0, message: `#define ${name} 后面没写内容：#define 名字 内容` };
    return { name, value };
  }

  const aliasRest = stripWordPrefix(s, 'alias');
  if (aliasRest !== null) {
    const t = aliasRest.trimStart();
    const m = /^(\S+)\s*=\s*([\s\S]*)$/.exec(t);
    if (!m) return { line: 0, message: 'alias 的写法是 alias 名字 = 内容，例如：alias PI = 3.14' };
    const name = m[1];
    const value = m[2].trim();
    if (!value) return { line: 0, message: `alias ${name} = 后面没写内容` };
    return { name, value };
  }

  if (!s.startsWith('换')) return null;
  const rest0 = s.slice(1);
  // 「换」后面必须是空白，否则 换行/换算 这类普通标识符会被误判
  if (!rest0 || !/^\s/.test(rest0)) return null;
  const rest = rest0.trimStart();
  const nameEnd = rest.search(/\s/);
  const name = nameEnd < 0 ? rest : rest.slice(0, nameEnd);
  if (!name) {
    return { line: 0, message: '换 后面要写名字和内容，例如 换 你好 成 print("你好")（推荐用 alias 名字 = 内容）' };
  }
  const after0 = (nameEnd < 0 ? '' : rest.slice(nameEnd)).trimStart();
  if (!after0.startsWith('成') || (after0.length > 1 && !/^\s/.test(after0.slice(1)))) {
    return { line: 0, message: `「换 ${name} …」少了「成」：写法是 换 名字 成 内容，或者用 alias ${name} = 内容` };
  }
  const value = after0.slice(1).trim();
  if (!value) return { line: 0, message: `「换 ${name} 成」后面没写内容：要把 ${name} 换成什么写出来` };
  return { name, value };
}

/** 展开一行：A→B、B→2 这种链会一路展开下去；
 *  自己引用自己（换 你好 成 print("你好")）时，展开中的名字当普通文字留着，
 *  两个别名互相指（a→b、b→a）直接报错，不许死循环。 */
function expandAliasLine(
  line: string,
  table: { name: string; value: string }[],
  stack: number[]
): { text: string; error?: string } {
  if (stack.length > LIMITS.aliasDepth) return { text: line, error: `别名套得太深（当前 ${stack.length} 层，上限 ${LIMITS.aliasDepth} 层），多半是互相指了` };
  let out = '';
  let i = 0;
  while (i < line.length) {
    let hit = -1;
    for (let k = 0; k < table.length; k++) {
      const { name } = table[k];
      if (!name || !line.startsWith(name, i)) continue;
      const prevOk = i === 0 || !isWordChar(line[i - 1]);
      const nextOk = i + name.length >= line.length || !isWordChar(line[i + name.length]);
      if (prevOk && nextOk) { hit = k; break; }
    }
    if (hit < 0) { out += line[i]; i++; continue; }
    const { name, value } = table[hit];
    if (stack.includes(hit)) {
      // 自己引用自己：当成普通文字（C 的 blue paint），否则永远展开不完
      if (stack[stack.length - 1] === hit) { out += name; i += name.length; continue; }
      return { text: line, error: `「${table[stack[stack.length - 1]].name}」和「${name}」互相指` };
    }
    const sub = expandAliasLine(value, table, [...stack, hit]);
    if (sub.error) return { text: line, error: sub.error };
    out += sub.text;
    i += name.length;
  }
  return { text: out };
}

export function expandAliases(src: string): { text: string; errors: AliasError[] } {
  const table: { name: string; value: string }[] = [];
  const errors: AliasError[] = [];
  const text = src.replace(/^\uFEFF/, '').replace(/\r\n?/g, '\n');
  const out = text.split('\n').map((raw, idx) => {
    const ln = idx + 1;
    const def = parseAliasDef(raw);
    if (def === null) {
      if (!table.length) return raw;
      const r = expandAliasLine(raw, table, []);
      if (r.error) {
        errors.push({ line: ln, message: `别名绕成环了：${r.error}。检查一下你的 alias / #define 有没有互相指` });
        return raw;
      }
      return r.text;
    }
    if ('message' in def) {
      errors.push({ line: ln, message: def.message });
      return '';
    }
    // 定义行变成空行：行号不变
    const slot = table.find((t) => t.name === def.name);
    if (slot) slot.value = def.value; else table.push({ name: def.name, value: def.value });
    return '';
  });
  return { text: out.join('\n'), errors };
}

/** 数一行里没闭合的括号（字符串里的不算）。与 Rust 内核的 bracket_depth 同语义。 */
function bracketDepth(code: string): number {
  let d = 0;
  let inStr: string | null = null;
  let esc = false;
  for (let i = 0; i < code.length; i++) {
    const c = code[i];
    if (inStr) {
      if (esc) esc = false;
      else if (c === '\\') esc = true;
      else if (c === inStr) inStr = null;
      continue;
    }
    if (c === '"' || c === "'") { inStr = c; continue; }
    if (c === '(' || c === '[' || c === '{') d++;
    else if (c === ')' || c === ']' || c === '}') d--;
  }
  return d;
}

/** 行尾的 { 是「块开始」还是「字典字面量开头」？
 *  前面还在等一个值（= ( [ , : ? 或运算符、return 之类）→ 字典，必须留着；
 *  前面已经是完整表达式（if x / for i in xs / fn f()）→ 块开始，删掉。 */
function isBlockBrace(code: string): boolean {
  const t = code.trimEnd();
  if (!t.endsWith('{')) return false;
  const before = t.slice(0, -1).trimEnd();
  if (before === '') return true;
  const last = before[before.length - 1];
  if ('=([,:?+-*/%&|<>!'.includes(last)) return false;
  // `f{…}` 是拼接字面量，不是块开始：f 必须是紧贴 { 的独立标识符
  if (/(^|[^A-Za-z0-9_\u4e00-\u9fa5])f$/.test(before)) return false;
  const parts = before.split(/\s+/);
  const word = (parts[parts.length - 1] ?? '').toLowerCase();
  if (['return', 'in', 'to', 'into', 'and', 'or', 'not'].includes(word)) return false;
  return true;
}

/** 头部行内联花括号体检查：`if (a) { print(1) }` 这种把块体挤在头部的写法
 *  以前会被静默丢掉（或者错位报成下一行"缩进不够"），这里提前拦住、指对路。
 *  不算内联体的：字典字面量（内容有 `:`，或只有裸键/逗号）、`f{…}` 拼接、
 *  括号里的 `{`、行尾单独开块的 `{`（那个在 splitSource 已经剥掉了）。 */
export function findInlineBraceBody(code: string): number | null {
  let inStr: string | null = null;
  let depth = 0;
  for (let i = 0; i < code.length; i++) {
    const c = code[i];
    if (inStr) {
      if (c === '\\') { i++; continue; }
      if (c === inStr) inStr = null;
      continue;
    }
    if (c === '"' || c === "'") { inStr = c; continue; }
    if (c === '(' || c === '[') { depth++; continue; }
    if (c === ')' || c === ']') { depth--; continue; }
    if (c !== '{' || depth > 0) continue;
    const before = code.slice(0, i).trimEnd();
    if (/(^|[^A-Za-z0-9_\u4e00-\u9fa5])f$/.test(before)) continue; // f{ 拼接
    let d2 = 0;
    let s2: string | null = null;
    let hasColon = false;
    let hasCode = false;
    let bareKeys = true;
    let j = i + 1;
    for (; j < code.length; j++) {
      const c2 = code[j];
      if (s2) {
        if (c2 === '\\') { j++; continue; }
        if (c2 === s2) s2 = null;
        continue;
      }
      if (c2 === '"' || c2 === "'") { s2 = c2; bareKeys = false; continue; }
      if (c2 === '{') { d2++; bareKeys = false; continue; }
      if (c2 === '}') {
        if (d2 === 0) break;
        d2--;
        continue;
      }
      if (d2 === 0) {
        if (c2 === ':') hasColon = true;
        if (!/\s/.test(c2)) hasCode = true;
        if (!/[A-Za-z0-9_\u4e00-\u9fa5,]/.test(c2)) bareKeys = false;
      }
    }
    if (j >= code.length) continue; // 没配对：不是同行内联体
    if (hasColon || bareKeys) continue; // 字典字面量
    if (hasCode) return i + 1;
  }
  return null;
}

function splitSource(src: string): Line[] {
  const out: Line[] = [];
  const text = src.replace(/^\uFEFF/, '').replace(/\r\n?/g, '\n');
  text.split('\n').forEach((rawLine, idx) => {
    const expanded = rawLine.replace(/\t/g, '    ');
    const indent = expanded.length - expanded.trimStart().length;
    const trimmed = expanded.trim();
    if (trimmed === '') return;
    // 注释只有一种写法：斜杠星 到行尾（不用闭合）。老写法 `--` 在 codePart 里报错。
    // `//` 不是注释，它是整除运算符。
    const { code, comment } = codePart(trimmed, idx + 1);
    const isComment = code.trim() === '';
    // 行尾分号忽略（core.json 承诺「行尾 ; 可选」）：`print(3);` 合法，
    // 但一行多句 `print(1); print(2)` 不支持——中间的分号不在行尾，照旧报错。
    const noSemi = code.replace(/;+\s*$/, '').trim();
    const raw = isComment ? code.trim() : noSemi;
    const cleaned = isComment ? ''
      : (isBlockBrace(raw) ? raw.replace(/\{\s*$/, '').trim() : raw);
    // 多行字面量：上一行括号还没闭合，就把它接到上一行后面。
    // 增量维护 openDepth，别每次重扫整段——几千行的配置表那样会变成 O(n²)。
    const last = out[out.length - 1];
    if (last && (last.openDepth ?? 0) > 0) {
      last.openDepth = (last.openDepth ?? 0) + bracketDepth(cleaned);
      last.code = (last.code + ' ' + cleaned).trim();
      last.raw = (last.raw + ' ' + trimmed).trim();
      return;
    }
    out.push({
      no: idx + 1, indent, code: cleaned, raw: trimmed, comment, isComment,
      skipped: false, openDepth: bracketDepth(cleaned)
    });
  });
  return out;
}

export function parseProgram(file: string, src: string): Program {
  // 块注释先剥掉（字符替换成空格，行列号不变），再走别名展开和逐行流程
  const bc = stripBlockComments(src);
  const aliasInfo = expandAliases(bc.text);
  const lines = splitSource(aliasInfo.text);
  const diagnostics: Diagnostic[] = [];
  let i = 0;

  const diag = (severity: Diagnostic['severity'], message: string, span: Span, code = 'parse'): void => {
    diagnostics.push({ severity, message, code, span });
  };

  const spanAt = (line: number, col: number, endCol = col + 1): Span => ({ file, line, col, endLine: line, endCol });

  for (const e of bc.errors) {
    diag('error', e.message, spanAt(e.line, e.col, e.col + 2), 'block-comment');
  }
  for (const w of bc.warnings) {
    diag('warning', w.message, spanAt(w.line, w.col, w.col + 2), 'block-comment');
  }
  for (const e of aliasInfo.errors) {
    diag('error', e.message, spanAt(e.line, 1, 2), 'alias');
  }

  const stmtSpan = (ln: Line, col = ln.indent + 1, endCol = ln.indent + Math.max(1, ln.code.length)): Span => ({
    file, line: ln.no, col, endLine: ln.no, endCol
  });

  const tokensOf = (ln: Line, code = ln.code, col = ln.indent + 1): Token[] => {
    const toks = tokenizeLine(code, ln.no, col);
    return toks.slice(0, -1); // 去掉 eof，按需补
  };

  /** 块体挤在头部同一行（`if x { print(1) }`）会被静默丢掉，这里定向拦住指路 */
  const checkInlineBraceBody = (ln: Line, first: Token, kw: string): void => {
    if (findInlineBraceBody(ln.code) !== null) {
      throw new ParseError(
        `${kw} 这一行把块体写在了花括号里——块体要另起一行多缩进 1 格写；` +
        `行尾单独一个 { 可以开块，} else { 可以接分支，但 { 语句 } 挤在同一行不支持`,
        first, 'inline-block'
      );
    }
  };

  const parserFor = (toks: Token[]): ExprParser => {
    const last = toks[toks.length - 1];
    const tail: Token = last ? { k: 'eof', v: '', line: last.line, col: last.endCol, endCol: last.endCol } : { ...EOF, line: 1, col: 1 };
    return new ExprParser([...toks, tail], file);
  };

  const exprOf = (toks: Token[]): Expr => parserFor(toks).parseAll();

  const stripParens = (s: string): string => {
    const t = s.trim().replace(/\{\s*$/, '').trim();
    if (t.startsWith('(') && t.endsWith(')')) return t.slice(1, -1).trim();
    return t;
  };

  const toTarget = (e: Expr): Target => {
    // *p = 值：写到指针指向的那一格
    if (e.k === 'un' && e.op === '*') {
      return { k: 'deref', ptr: e.a, file, line: e.line, col: e.col, endLine: e.endLine, endCol: e.endCol };
    }
    if (e.k === 'var') return { k: 'var', name: e.name, file, line: e.line, col: e.col, endLine: e.endLine, endCol: e.endCol };
    if (e.k === 'member') return { k: 'member', obj: e.obj, name: e.name, file, line: e.line, col: e.col, endLine: e.endLine, endCol: e.endCol };
    if (e.k === 'idx') return { k: 'idx', obj: e.obj, index: e.index, file, line: e.line, col: e.col, endLine: e.endLine, endCol: e.endCol };
    diag('error', '这里只能给变量、成员或下标赋值', {
      file, line: e.line, col: e.col, endLine: e.endLine, endCol: e.endCol
    }, 'assign-target');
    return { k: 'var', name: '_', file, line: e.line, col: e.col, endLine: e.endLine, endCol: e.endCol };
  };

  /* 缩进块嵌套上限，和 Rust limits.rs 的 NEST（200）严格对齐。
   * 没有这道闸，几千层 if 会把栈打穿，抛出来的是看不懂的 RangeError。 */
  let blockDepth = 0;
  const MAX_BLOCK_DEPTH = Number.MAX_SAFE_INTEGER;

  const parseBlock = (minIndent: number): Stmt[] => {
    blockDepth += 1;
    if (blockDepth > MAX_BLOCK_DEPTH) {
      blockDepth -= 1;
      const ln = lines[i];
      throw new ParseError(
        `块嵌套太深（超过 ${MAX_BLOCK_DEPTH} 层）停下来了。拆成几个函数，或者把判断反过来写`,
        { k: 'eof', v: '', line: ln?.no ?? 1, col: 1, endCol: 1 },
        'nest'
      );
    }
    try {
      const body: Stmt[] = [];
      while (i < lines.length) {
        const ln = lines[i];
        if (ln.skipped) { i++; continue; }
        if (ln.indent < minIndent) break;
        const stmt = parseStatement();
        if (stmt) body.push(stmt);
      }
      return body;
    } finally {
      blockDepth -= 1;
    }
  };

  const parseBodyOf = (indent: number, allowEmpty = false): Stmt[] => {
    const body = parseBlock(indent + 1);
    if (body.length === 0 && !allowEmpty) {
      /* 块是空的：最可能是缩进没跟上。这里直接指出"哪一行少缩进了、差几个空格"，
       * 而不是让它掉到外层、过几行再冒出个"这条语句看不懂"。
       * 函数体允许为空（什么都不做 = 返回 null），allowEmpty=true 时不报。 */
      const nxt = lines[i];
      if (nxt && nxt.indent <= indent && nxt.code) {
        if (nxt.indent === indent) {
          diag(
            'error',
            `第 ${nxt.no} 行缩进不够：这一行和上一行缩进相同（都是 ${indent} 个空格），` +
            `但上一行开了一个块，属于块里的代码要再多缩进 1 格以上`,
            { file, line: nxt.no, col: 1, endLine: nxt.no, endCol: nxt.indent + 1 }
          );
        } else {
          diag(
            'error',
            `第 ${nxt.no} 行缩进不够：上一行缩进 ${indent} 个空格，这一行只有 ${nxt.indent} 个；` +
            `属于上一行块里的代码要再多缩进至少 ${indent + 1 - nxt.indent} 个空格`,
            { file, line: nxt.no, col: 1, endLine: nxt.no, endCol: nxt.indent + 1 }
          );
        }
      }
    }
    return body;
  };

  const unknown = (ln: Line, hint: string | null): Stmt => ({ k: 'unknown', raw: ln.code || ln.raw, hint, ...stmtSpan(ln) });

  /** 一行解析失败时的"抢救"：只要还能认出声明/函数/类的骨架，就把那个节点留下来。
   *  这是解析器层面的错误恢复，不是给编辑器打的补丁——
   *  补全、大纲、重命名、跳转定义读的都是同一棵 AST，一处恢复到处受益，
   *  也就用不着再去源码里用正则应扫一遍名字了。 */
  const salvage = (ln: Line): Stmt | null => {
    let toks: Token[];
    try {
      toks = tokenizeLine(codePart(ln.code).code, ln.no, 1);
    } catch {
      return null;
    }
    if (toks.length < 2) return null;
    const head = toks[0];
    const nameTok = toks[1];
    if (nameTok.k !== 'ident') return null;
    const span = stmtSpan(ln);

    // int x = （右边写了一半）→ 变量声明，值是 null
    if (head.k === 'ident' && (TYPE_WORDS.has(head.v) || head.v === 'list' || head.v === 'dict')) {
      // addr 是 ptr 的新名字（写起来更贴切），内部还是同一个类型
      const ty: TypeName = head.v === 'addr' ? 'ptr' : (head.v as TypeName);
      return { k: 'decl', type: ty, name: nameTok.v, nameCol: nameTok.col, init: null, ...span };
    }
    // fn 名字( → 空函数（fn / class 在词法里是关键字，不是 ident）
    if ((head.k === 'ident' || head.k === 'kw')
      && (head.v === 'fn' || head.v === 'function' || head.v === 'func' || head.v === 'Function')) {
      return { k: 'funcDef', name: nameTok.v, nameCol: nameTok.col, params: [], retType: null, body: [], ...span };
    }
    // class 名字 → 空类
    if ((head.k === 'ident' || head.k === 'kw') && head.v === 'class') {
      return { k: 'classDef', name: nameTok.v, nameCol: nameTok.col, base: null, fields: [], methods: [], ...span };
    }
    return null;
  };

  const recover = (ln: Line, e: unknown): Stmt => {
    const msg = e instanceof ParseError ? e.message : e instanceof LexError ? e.message : String(e);
    const where = e instanceof ParseError
      ? spanAt(e.tok.line, e.tok.col, e.tok.endCol)
      : e instanceof LexError
        ? spanAt(e.line, e.col)
        : stmtSpan(ln);
    diag('error', msg, where, e instanceof ParseError ? e.code : 'lex');
    while (i < lines.length && lines[i].indent > ln.indent) i++;
    // 能认出骨架就留下节点（名字不会丢），认不出才降级成 unknown
    return salvage(ln) ?? unknown(ln, suggestFor(ln.code));
  };

  /* ── 分支合并：} else { / } elif (…) { 与独立行 else / elif ── */
  const mergeBranches = (branches: IfBranch[], indent: number, elseBox: { body: Stmt[] | null }): void => {
    for (;;) {
      /* 注释行 / 空行不是代码，夹在 if 和 elif 中间时不能把链断掉。
       * 以前这里遇到 code 为空就直接 return，于是 `if` … `-- 注释` … `elif` 变成
       * "elif 前面没有对应的 if"——插一句注释就报错，纯属自找麻烦。 */
      while (lines[i] && (lines[i].skipped || lines[i].isComment || !lines[i].code)) i++;
      const ln = lines[i];
      if (!ln || ln.skipped) return;
      let code = ln.code;
      if (!code) return;
      let braceClose = false;
      if (code.startsWith('}')) {
        braceClose = true;
        code = code.replace(/^\}\s*/, '').trim();
      }
      if (!code) return;
      const isElif = /^elif\b/.test(code);
      const isElse = /^else\b/.test(code);
      if (!isElif && !isElse) return;
      const sameIndent = ln.indent === indent || (braceClose && ln.indent <= indent + 1);
      if (!sameIndent) return;

      i++;
      if (isElse) {
        elseBox.body = parseBodyOf(ln.indent);
        return;
      }
      const condSrc = stripParens(code.replace(/^elif\b/, ''));
      let cond: Expr | null = null;
      if (condSrc) {
        try {
          const col = ln.indent + 1 + code.indexOf('elif') + 4;
          cond = exprOf(tokensOf(ln, condSrc, col));
        } catch (e) {
          recover(ln, e);
          return;
        }
      }
      branches.push({ cond, body: parseBodyOf(ln.indent), line: ln.no });
    }
  };

  const parseStatement = (): Stmt | null => {
    const ln = lines[i];
    if (ln.skipped) { i++; return null; }
    if (ln.isComment) {
      i++;
      const text = (ln.comment ?? '').trim();
      const group = /^[─-].*[─-]$/.test(text);
      return { k: 'comment', text, group, ...stmtSpan(ln) };
    }
    try {
      const s = parseLine(ln);
      // 块状语句的 span 补到块末尾：类/函数/if/循环都一样处理
      return s ? withBodySpan(s) : s;
    } catch (e) {
      i++;
      return withBodySpan(recover(ln, e));
    }
  };

  const parseLine = (ln: Line): Stmt | null => {
    let code = ln.code;
    if (code.startsWith('}')) code = code.replace(/^\}\s*/, '').trim();
    if (!code) { i++; return null; }

    const toks = tokensOf(ln, code);
    if (!toks.length) { i++; return null; }
    const first = toks[0];
    const word = first.v;
    // function / return / import / class 在词法层是关键字，这里与普通标识符一视同仁
    const isIdent = first.k === 'ident' || first.k === 'kw';

    if (isIdent) {
      /* legacy 黄提示：旧写法保持兼容（README 对照表），但新代码请用正式名。
       * 只在真的当函数定义/continue 用的时候提示，别把叫这些名字的变量误伤。 */
      if (FUNC_WORDS.has(word) && word !== 'fn' && toks[1]?.k === 'ident') {
        const what = toks[2]?.v === '=' ? '函数别名' : '函数定义';
        diag('info', `${what}的旧写法「${word}」还能用，正式写法是 fn（行为完全一样）`, stmtSpan(ln), 'legacy');
      } else if (word === 'balo' && toks.length === 1) {
        diag('info', '「balo」是旧写法，正式写法是 continue', stmtSpan(ln), 'legacy');
      }
      switch (word) {
        case 'class': return parseClass(ln, toks);
        case 'if': return parseIf(ln, toks);
        case 'elif': throw new ParseError('elif 前面没有对应的 if', first, 'stray-elif');
        case 'else': throw new ParseError('else 前面没有对应的 if', first, 'stray-else');
        case 'while': return parseWhile(ln, toks);
        case 'repeat': return parseRepeat(ln, toks);
        case 'for': return parseFor(ln, toks);
        case 'forever': return parseForever(ln);
        case 'main':
          if (toks[1]?.v === 'loop') return parseForever(ln);
          break;
        case 'wait': return parseWait(ln, toks);
        case 'break':
          // 只有单独成句才是跳转；break += 1 这类要按变量处理
          if (toks.length === 1) { i++; return { k: 'break', ...stmtSpan(ln) }; }
          break;
        case 'out':
          if (toks.length === 1) {
            throw new ParseError('out 已经取消，改成 break（两个名字做同一件事，留一个就够了）', toks[0], 'stmt');
          }
          break;
        case 'balo':
        case 'continue':
          if (toks.length === 1) { i++; return { k: 'continue', ...stmtSpan(ln) }; }
          break;
        case 'stop':
          if (toks.length === 1) { i++; return { k: 'stop', ...stmtSpan(ln) }; }
          if (toks[1]?.v === 'all' || toks[1]?.v === 'now' || toks[1]?.v === 'script') {
            // 四个名字一个行为，留一个就够了
            throw new ParseError(`stop ${toks[1].v} 已经合并：直接写 stop`, toks[0], 'stmt');
          }
          break;
        case 'return': {
          i++;
          const rest = toks.slice(1);
          if (!rest.length) return { k: 'return', value: null, ...stmtSpan(ln) };
          // return a, b → 返回列表 [a, b]
          const rp = parserFor(rest);
          const first = rp.parseExpr(0);
          if (rp.at(',')) {
            const items: Expr[] = [first];
            while (rp.at(',')) { rp.eat(); items.push(rp.parseExpr(0)); }
            if (!rp.atEnd()) throw new ParseError('return 后面多了内容', rp.cur, 'return');
            return { k: 'return', value: { k: 'list', items, file, line: ln.no, col: 1, endLine: ln.no, endCol: 1 }, ...stmtSpan(ln) };
          }
          if (!rp.atEnd()) throw new ParseError('return 后面多了内容', rp.cur, 'return');
          return { k: 'return', value: first, ...stmtSpan(ln) };
        }
        case 'throw': {
          i++;
          const rest = toks.slice(1);
          if (!rest.length) throw new ParseError('throw 后面要跟要抛出的值', toks[0], 'throw');
          return { k: 'throw', value: exprOf(rest), ...stmtSpan(ln) };
        }
        case 'try': return parseTry(ln, toks);
        case 'catch': throw new ParseError('catch 要跟在 try 块后面', toks[0], 'stray-catch');
        case 'finally': throw new ParseError('finally 要跟在 try 块后面', toks[0], 'stray-finally');
        case 'ask': return parseAsk(ln, toks);
        case 'print':
          return parsePrint(ln, toks);   // print(a) 与 print a 都走这里，括号可选
        case '报告':
        case 'report':
          return parseReport(ln, toks);  // 写法跟 print 一样，输出到右侧「报告」
        case '调试':
        case 'debug':
          return parseDebug(ln, toks);   // 调试 报告/警告/报错 内容：带颜色，纯给开发者看
        case 'import': return parseImport(ln, toks);
        case 'time':
          if (toks[1]?.v === 'read') { i++; return { k: 'timeRead', ...stmtSpan(ln) }; }
          if (toks[1]?.v === 'reset') { i++; return { k: 'timeReset', ...stmtSpan(ln) }; }
          break;
        case 'list':
          if (toks.length === 2 && toks[1].k === 'ident') {
            i++;
            return { k: 'decl', type: 'list', name: toks[1].v, nameCol: toks[1].col, init: null, ...stmtSpan(ln) };
          }
          break;
        case 'dict':
          if (toks[1]?.k === 'ident') return parseDict(ln, toks);
          break;
        case 'add':
          if (toks[1]?.v !== '(') return parseListAdd(ln, toks);
          break;
        case 'insert':
          if (toks[1]?.v !== '(') return parseListInsert(ln, toks);
          break;
        case 'replace':
          if (toks[1]?.v !== '(' && toks[1]?.v !== '=') return parseListReplace(ln, toks);
          break;
        case 'read':
          if (toks[1]?.v !== '(' && toks[1]?.v !== '=') return parseListRead(ln, toks);
          break;
        case 'del':
          if (toks[1]?.v !== '(' && toks[1]?.v !== '=') return parseListDelete(ln, toks);
          break;
        case 'len':
          if (toks[1]?.v !== '(' && toks[1]?.v !== '=') return parseLen(ln, toks);
          break;
      }

      // fn 别名：fn g = double → g = double（函数当值，跟普通赋值同一条路）
      if (FUNC_WORDS.has(word) && toks[1]?.k === 'ident' && toks[2]?.v === '=') {
        const p = parserFor(toks.slice(3)); // 跳过 fn 名字 =，从右值开始
        const value = p.parseExpr(0);
        if (!p.atEnd()) throw new ParseError('赋值号右边多了内容', p.cur, 'assign');
        i++;
        return {
          k: 'assign',
          target: { k: 'var', name: toks[1].v, file, line: toks[1].line, col: toks[1].col, endLine: toks[1].line, endCol: toks[1].endCol },
          op: '=',
          value,
          ...stmtSpan(ln)
        };
      }
      if (FUNC_WORDS.has(word) && (word !== 'f' || toks[1]?.k === 'ident')) return parseFuncDef(ln, toks);
    }

    if (first.k === 'kw' && first.v === 'class') return parseClass(ln, toks);

    /* 解构赋值：a, b = f() / int a, int b = f() */
    if (isIdent) {
      const names: { name: string; line: number; col: number }[] = [];
      let k = 0;
      let ok = true;
      for (;;) {
        // 允许写类型：int low, int high = f()
        if (toks[k]?.k === 'ident' && TYPE_WORDS.has(toks[k].v) && toks[k + 1]?.k === 'ident') k++;
        const t = toks[k];
        if (!t || t.k !== 'ident') { ok = false; break; }
        names.push({ name: t.v, line: t.line, col: t.col });
        k++;
        if (toks[k]?.v === ',') { k++; continue; }
        break;
      }
      if (ok && names.length >= 2 && toks[k]?.v === '=') {
        const dp = parserFor(toks.slice(k + 1));
        const value = dp.parseExpr(0);
        if (!dp.atEnd()) throw new ParseError('解构赋值右边多了内容', dp.cur, 'destructure');
        i++;
        return { k: 'destructure', names, value, ...stmtSpan(ln) };
      }
    }

    /* 变量声明：int a = 1 */
    /* 带返回类型的函数：`int add(a, b)` —— 返回类型写在函数名前面，
     * 和变量声明 `int x` 一个写法。形状是「类型 名字 (」就按函数定义处理。 */
    if (isIdent && TYPE_WORDS.has(word) && toks[1]?.k === 'ident' && toks[2]?.v === '(') {
      return parseFuncDef(ln, toks, word);
    }

    if (isIdent && TYPE_WORDS.has(word) && toks[1]?.k === 'ident') {
      const p = parserFor(toks.slice(2));
      let init: Expr | null = null;
      if (p.at('=')) { p.eat(); init = p.parseExpr(0); }
      else if (!p.atEnd()) throw new ParseError(`变量声明「${word} ${toks[1].v}」后面多出了内容`, p.cur, 'decl');
      i++;
      return { k: 'decl', type: (word === 'addr' ? 'ptr' : word) as TypeName, name: toks[1].v, nameCol: toks[1].col, init, ...stmtSpan(ln) };
    }

    /* 类类型声明：Person p = new Person(…) —— 类型名只作标注，按 var 处理 */
    if (isIdent && toks.length >= 4 && toks[1]?.k === 'ident' && toks[2]?.v === '=') {
      const p = parserFor(toks.slice(3));
      const init = p.parseExpr(0);
      if (!p.atEnd()) throw new ParseError('声明语句右边多了内容', p.cur, 'decl');
      i++;
      return { k: 'decl', type: 'var', name: toks[1].v, nameCol: toks[1].col, init, ...stmtSpan(ln) };
    }

    /* 前缀自增自减：++i / --i（后缀 i++ 在下面表达式语句里处理） */
    if (first.k === 'op' && (first.v === '++' || first.v === '--') && toks.length >= 2 && (toks[1].k === 'ident' || toks[1].k === 'kw')) {
      const delta = (first.v === '++' ? 1 : -1) as 1 | -1;
      const p = parserFor(toks.slice(1));
      const target = p.parseExpr(0);
      if (!p.atEnd()) throw new ParseError('自增自减后面不能再有内容', p.cur, 'incdec');
      i++;
      return { k: 'incdec', target: toTarget(target), delta, prefix: true, ...stmtSpan(ln) };
    }

    /* 赋值 / 自增自减 / 表达式语句 */
    const p = parserFor(toks);
    const firstExpr = p.parseExpr(0);

    if (!p.atEnd() && p.cur.k === 'op' && ASSIGN_OPS.has(p.cur.v)) {
      const op = p.eat().v as AssignOp;
      const value = p.parseExpr(0);
      if (!p.atEnd()) throw new ParseError('赋值号右边多了内容', p.cur, 'assign');
      i++;
      return { k: 'assign', target: toTarget(firstExpr), op, value, ...stmtSpan(ln) };
    }
    if (!p.atEnd() && (p.cur.v === '++' || p.cur.v === '--')) {
      const delta = (p.cur.v === '++' ? 1 : -1) as 1 | -1;
      p.eat();
      if (!p.atEnd()) throw new ParseError('自增自减后面不能再有内容', p.cur, 'incdec');
      i++;
      return { k: 'incdec', target: toTarget(firstExpr), delta, prefix: false, ...stmtSpan(ln) };
    }
    if (!p.atEnd()) throw new ParseError(`这条语句看不懂：${describeTok(p.cur)}`, p.cur, 'trailing');

    /* 指针新写法：write(地址, 值) 单独成句 → 等价的 *地址 = 值。
     * 它没有返回值，所以只能当语句用（写成表达式会明确报错）。 */
    if (firstExpr.k === 'call' && firstExpr.callee.k === 'var' && firstExpr.callee.name === 'write') {
      if (firstExpr.args.length !== 2) {
        throw new ParseError('write 要写成 write(地址, 值)，两个参数', toks[0], 'write');
      }
      i++;
      return {
        k: 'assign',
        target: { k: 'deref', ptr: firstExpr.args[0], file: firstExpr.file, line: firstExpr.line, col: firstExpr.col, endLine: firstExpr.endLine, endCol: firstExpr.endCol },
        op: '=',
        value: firstExpr.args[1],
        ...stmtSpan(ln)
      };
    }

    i++;
    return { k: 'expr', expr: firstExpr, ...stmtSpan(ln) };
  };

  /* ── 各语句 ── */

  const parseIf = (ln: Line, toks: Token[]): Stmt => {
    i++;
    let rest = toks.slice(1);
    let isIfOut = false;
    if (rest[0]?.v === 'out') { isIfOut = true; rest = rest.slice(1); }

    let cond: Expr | null = null;
    if (rest.length) cond = parserFor(rest).parseExpr(0);
    if (isIfOut) {
      if (!cond) throw new ParseError('if out 需要一个条件', toks[0], 'if-out');
      return { k: 'ifOut', cond, ...stmtSpan(ln) };
    }
    // 光秃秃的 if 不能默默放行：那样整段分支会变成永远不执行的死代码
    if (!cond) throw new ParseError('if 后面要跟条件，例如 if (a > 1)', toks[0], 'if-no-cond');
    checkInlineBraceBody(ln, toks[0], 'if');
    const branches: IfBranch[] = [{ cond, body: parseBodyOf(ln.indent), line: ln.no }];
    const elseBox: { body: Stmt[] | null } = { body: null };
    mergeBranches(branches, ln.indent, elseBox);
    return { k: 'if', branches, elseBody: elseBox.body, ...stmtSpan(ln) };
  };

  const parseWhile = (ln: Line, toks: Token[]): Stmt => {
    i++;
    checkInlineBraceBody(ln, toks[0], 'while');
    const cond = parserFor(toks.slice(1)).parseExpr(0);
    return { k: 'while', cond, body: parseBodyOf(ln.indent), ...stmtSpan(ln) };
  };

  const parseRepeat = (ln: Line, toks: Token[]): Stmt => {
    i++;
    checkInlineBraceBody(ln, toks[0], 'repeat');
    const count = parserFor(toks.slice(1)).parseExpr(0);
    return { k: 'repeat', count, body: parseBodyOf(ln.indent), ...stmtSpan(ln) };
  };

  const parseForever = (ln: Line): Stmt => {
    i++;
    checkInlineBraceBody(ln, { k: 'kw', v: 'forever', line: ln.no, col: ln.indent + 1, endCol: ln.indent + 8 }, 'forever');
    return { k: 'forever', body: parseBodyOf(ln.indent), ...stmtSpan(ln) };
  };

  const parseWait = (ln: Line, toks: Token[]): Stmt => {
    i++;
    if (toks[1]?.v === 'until') {
      const cond = parserFor(toks.slice(2)).parseExpr(0);
      return { k: 'waitUntil', cond, body: parseBodyOf(ln.indent), ...stmtSpan(ln) };
    }
    const seconds = parserFor(toks.slice(1)).parseExpr(0);
    return { k: 'wait', seconds, ...stmtSpan(ln) };
  };

  const parseTry = (ln: Line, _toks: Token[]): Stmt => {
    i++;
    const body = parseBodyOf(ln.indent);
    let catchName: string | null = null;
    let catchBody: Stmt[] | null = null;
    let finallyBody: Stmt[] | null = null;

    for (;;) {
      const L = lines[i];
      if (!L || L.skipped) break;
      let code = L.code;
      let brace = false;
      if (code.startsWith('}')) { brace = true; code = code.replace(/^\}\s*/, '').trim(); }
      if (!code) break;
      const sameIndent = L.indent === ln.indent || (brace && L.indent <= ln.indent + 1);
      if (!sameIndent) break;

      if (/^catch\b/.test(code)) {
        const rest = code.replace(/^catch\b/, '').trim();
        catchName = rest ? rest.split(/[\s(]/)[0].replace(/\)$/, '') : null;
        i++;
        catchBody = parseBodyOf(L.indent);
        continue;
      }
      if (/^finally\b/.test(code)) {
        i++;
        finallyBody = parseBodyOf(L.indent);
        continue;
      }
      break;
    }

    if (!catchBody && !finallyBody) {
      diag('warning', 'try 后面没有 catch 也没有 finally，块里的错误会直接抛出去', stmtSpan(ln), 'try-bare');
    }
    return { k: 'try', body, catchName, catchBody, finallyBody, ...stmtSpan(ln) };
  };

  const parseFor = (ln: Line, toks: Token[]): Stmt => {
    i++;
    checkInlineBraceBody(ln, toks[0], 'for');
    const varTok = toks[1];
    if (!varTok || varTok.k !== 'ident') throw new ParseError('for 后面要跟循环变量名', toks[0], 'for');

    let valueName: string | null = null;
    let cursor = 2;
    if (toks[2]?.v === ',') {
      const v2 = toks[3];
      if (!v2 || v2.k !== 'ident') throw new ParseError('for a, b 里的第二项要是变量名', toks[2], 'for');
      valueName = v2.v;
      cursor = 4;
    }

    if (toks[cursor]?.v === '=') {
      const p = parserFor(toks.slice(cursor + 1));
      const from = p.parseExpr(0);
      if (!p.at('to')) throw new ParseError('计数循环要写成「for i = 1 to 10」', p.cur, 'for');
      p.eat();
      const to = p.parseExpr(0);
      let step: Expr | null = null;
      if (!p.atEnd()) {
        if (!p.at('step')) throw new ParseError('这里只能写 step 步长', p.cur, 'for');
        p.eat();
        step = p.parseExpr(0);
      }
      return {
        k: 'forRange', varName: varTok.v, nameCol: varTok.col, from, to, step, inclusive: true,
        body: parseBodyOf(ln.indent), ...stmtSpan(ln)
      };
    }
    if (toks[cursor]?.v !== 'in') {
      throw new ParseError('for 的写法：「for i in 集合」/「for i in range(n)」/「for i = 1 to 10」', toks[cursor] ?? toks[0], 'for');
    }
    const iter = parserFor(toks.slice(cursor + 1)).parseExpr(0);

    if (iter.k === 'call' && iter.callee.k === 'var' && iter.callee.name === 'range') {
      const a = iter.args;
      if (!a.length) throw new ParseError('range 需要至少一个参数', toks[0], 'range');
      if (a.length > 3) throw new ParseError('range 最多接受三个参数（起点, 终点, 步长）', toks[0], 'range');
      const from = a.length >= 2 ? a[0] : null;
      const to = a.length >= 2 ? a[1] : a[0];
      const step = a.length >= 3 ? a[2] : null;
      return {
        k: 'forRange', varName: varTok.v, nameCol: varTok.col, from, to, step, inclusive: false,
        body: parseBodyOf(ln.indent), ...stmtSpan(ln)
      };
    }
    return { k: 'forIn', varName: varTok.v, nameCol: varTok.col, valueName, iter, body: parseBodyOf(ln.indent), ...stmtSpan(ln) };
  };

  const parseWaitUntilUnused = 0;
  void parseWaitUntilUnused;

  const parseDict = (ln: Line, toks: Token[]): Stmt => {
    const nameTok = toks[1];
    const p = parserFor(toks.slice(2));
    const target: Target = { k: 'var', name: nameTok.v, file, line: nameTok.line, col: nameTok.col, endLine: nameTok.line, endCol: nameTok.endCol };

    if (p.at('=')) {
      p.eat();
      const init = p.parseExpr(0);
      i++;
      return { k: 'decl', type: 'dict', name: nameTok.v, nameCol: nameTok.col, init, ...stmtSpan(ln) };
    }
    if (p.atEnd()) {
      i++;
      return { k: 'decl', type: 'dict', name: nameTok.v, nameCol: nameTok.col, init: null, ...stmtSpan(ln) };
    }
    if (p.at('key')) {
      p.eat();
      const key = p.parseExpr(0);
      if (!p.at('=')) throw new ParseError('dict 写入要写成「dict d key 键 = 值」', p.cur, 'dict');
      p.eat();
      const value = p.parseExpr(0);
      i++;
      return { k: 'dictSet', target, key, value, ...stmtSpan(ln) };
    }
    if (p.at('read') || p.at('del')) {
      const isRead = p.eat().v === 'read';
      const key = p.parseExpr(0);
      i++;
      return isRead
        ? { k: 'dictRead', target, key, ...stmtSpan(ln) }
        : { k: 'dictDelete', target, key, ...stmtSpan(ln) };
    }
    throw new ParseError('dict 的写法：「dict d key 键 = 值」/「dict d read 键」/「dict d del 键」/「dict d」', p.cur, 'dict');
  };

  const parseAsk = (ln: Line, toks: Token[]): Stmt => {
    i++;
    const rest = toks.slice(1);
    const question = rest.length
      ? parserFor(rest[0].v === '(' ? rest.slice(1, rest[rest.length - 1]?.v === ')' ? -1 : undefined) : rest).parseAll()
      : ({ k: 'str', v: '', ...stmtSpan(ln) } as Expr);
    return { k: 'ask', question, ...stmtSpan(ln) };
  };

  /** 报告：写法跟 print 一样，只是输出到右侧「报告」面板 */
  const parseReport = (ln: Line, toks: Token[]): Stmt => {
    i++;
    const p = parserFor(toks.slice(1));
    const args = p.at('(') ? p.parseArgs() : p.parseAllList();
    if (!p.atEnd()) throw new ParseError('报告 后面多了内容', p.cur, 'report');
    return { k: 'report', args, ...stmtSpan(ln) };
  };

  /** 调试输出：`调试 报告 内容`（蓝）/ `调试 警告 内容`（黄）/ `调试 报错 内容`（红）。
   * 也认函数式写法 调试(报告, 内容)。纯给开发者看的，不影响程序。 */
  const parseDebug = (ln: Line, toks: Token[]): Stmt => {
    i++;
    const levelWord = (v: string | undefined): 1 | 2 | 3 | null =>
      v === '报告' || v === 'report' || v === 'info' ? 1
      : v === '警告' || v === 'warn' || v === 'warning' ? 2
      : v === '报错' || v === 'error' || v === 'err' ? 3
      : null;
    // 两种写法：调试 报告 内容…   或   调试(报告, 内容)
    const loose = (p: ReturnType<typeof parserFor>): Expr[] => {
      // 汇编式：调试 报告 x "个" / 调试 警告 a, "个" 都认
      const args: Expr[] = [];
      for (;;) {
        if (p.at(',')) { p.eat(); continue; }
        if (p.atEnd()) break;
        args.push(p.parseExpr(0));
      }
      return args;
    };
    if (toks[1]?.v === '(') {
      const level = levelWord(toks[2]?.v);
      if (level === null) throw new ParseError('调试 后面要写级别：报告 / 警告 / 报错，比如 调试(报告, "好")', toks[0], 'debug');
      if (toks[3]?.v !== ',') throw new ParseError('调试(级别, 内容) 里级别后面要跟逗号，比如 调试(报告, "好")', toks[0], 'debug');
      const inner = toks.slice(4, toks[toks.length - 1]?.v === ')' ? -1 : undefined);
      const p = parserFor(inner);
      const args = p.atEnd() ? [] : loose(p);
      if (!p.atEnd()) throw new ParseError('调试 后面多了内容', p.cur, 'debug');
      return { k: 'debug', level, args, ...stmtSpan(ln) };
    }
    const level = levelWord(toks[1]?.v);
    if (level === null) {
      throw new ParseError('调试 后面要写级别：调试 报告 …（蓝）/ 调试 警告 …（黄）/ 调试 报错 …（红）', toks[0], 'debug');
    }
    const rest = toks.slice(2);
    const p = parserFor(rest);
    const args = rest.length === 0 ? [] : loose(p);
    if (!p.atEnd()) throw new ParseError('调试 后面多了内容', p.cur, 'debug');
    return { k: 'debug', level, args, ...stmtSpan(ln) };
  };

  const parsePrint = (ln: Line, toks: Token[]): Stmt => {
    i++;
    const p = parserFor(toks.slice(1));
    // print(a, b) 与 print a, b 都算数：括号是可选的，别逼用户记语法
    const args = p.at('(') ? p.parseArgs() : p.parseAllList();
    if (!p.atEnd()) throw new ParseError('print 后面多了内容', p.cur, 'print');
    return { k: 'print', args, ...stmtSpan(ln) };
  };

  const parseImport = (ln: Line, toks: Token[]): Stmt => {
    i++;
    const t = toks[1];
    // `import os` 这种裸名字 = 标准库，不读文件（函数在解析阶段就收敛成内建名）
  if (t && t.k === 'ident' && isNamespace(t.v)) {
    return { k: 'nop', ...stmtSpan(ln) } as Stmt;
  }
  if (!t || t.k !== 'str') throw new ParseError('import 后面要跟字符串路径，例如 import "lib.co"', toks[0], 'import');
    return { k: 'import', target: t.v, argCol: t.col, argEndCol: t.endCol, ...stmtSpan(ln) };
  };

  const parseListAdd = (ln: Line, toks: Token[]): Stmt => {
    i++;
    const p = parserFor(toks.slice(1));
    const value = p.parseExpr(0);
    if (!p.at('to')) throw new ParseError('追加要写成「add 值 to 列表」', p.cur, 'list-add');
    p.eat();
    const target = toTarget(p.parseExpr(0));
    return { k: 'listAdd', value, target, ...stmtSpan(ln) };
  };

  const parseListInsert = (ln: Line, toks: Token[]): Stmt => {
    i++;
    const p = parserFor(toks.slice(1));
    const value = p.parseExpr(0);
    if (!p.at('to')) throw new ParseError('插入要写成「insert 值 to 列表 at 下标」', p.cur, 'list-insert');
    p.eat();
    const target = toTarget(p.parseExpr(0));
    if (!p.at('at')) throw new ParseError('插入要写成「insert 值 to 列表 at 下标」', p.cur, 'list-insert');
    p.eat();
    const index = p.parseExpr(0);
    return { k: 'listInsert', value, target, index, ...stmtSpan(ln) };
  };

  const parseListReplace = (ln: Line, toks: Token[]): Stmt => {
    i++;
    const p = parserFor(toks.slice(1));
    const target = toTarget(p.parseExpr(0));
    const index = p.parseExpr(0);
    if (!p.at('with')) throw new ParseError('替换要写成「replace 列表 下标 with 值」', p.cur, 'list-replace');
    p.eat();
    const value = p.parseExpr(0);
    return { k: 'listReplace', target, index, value, ...stmtSpan(ln) };
  };

  const parseListRead = (ln: Line, toks: Token[]): Stmt => {
    i++;
    const p = parserFor(toks.slice(1));
    const target = toTarget(p.parseExpr(0));
    const index = p.parseExpr(0);
    return { k: 'listRead', target, index, ...stmtSpan(ln) };
  };

  const parseListDelete = (ln: Line, toks: Token[]): Stmt => {
    i++;
    const p = parserFor(toks.slice(1));
    const target = toTarget(p.parseExpr(0));
    const index = p.atEnd() ? null : p.parseExpr(0);
    return { k: 'listDelete', target, index, ...stmtSpan(ln) };
  };

  const parseLen = (ln: Line, toks: Token[]): Stmt => {
    i++;
    const p = parserFor(toks.slice(1));
    return { k: 'lenOf', value: p.parseExpr(0), ...stmtSpan(ln) };
  };

  const parseFuncDef = (ln: Line, toks: Token[], retFromHead?: string): Stmt => {
    i++;
    let cursor = 1;
    let retType: string | null = retFromHead ?? null;

    // `fn int f(...)`：fn 后面也可以先写返回类型
    if (!retFromHead && toks[cursor]?.k === 'ident' && FUNC_MODIFIERS.has(toks[cursor].v) && toks[cursor + 1]?.k === 'ident') {
      retType = toks[cursor].v;
      cursor++;
    }
    const nameTok = toks[cursor];
    if (!nameTok || nameTok.k !== 'ident') throw new ParseError('函数定义要写函数名，例如 function hello(a, b)', toks[0], 'func-name');
    cursor++;

    let params: Param[] = [];
    let afterParams = toks.length;
    if (toks[cursor]?.v === '(') {
      const close = findClose(toks, cursor);
      params = parseParams(toks.slice(cursor + 1, close));
      afterParams = close + 1;
    } else if (toks[cursor]) {
      // 没写括号：函数名后面还有东西（fn g return "abc"）→ 和 Rust 一样报错，别静默吞掉
      afterParams = cursor;
    }
    if (toks[afterParams]) {
      throw new ParseError('函数签名后面多了内容——函数体另起一行缩进写', toks[afterParams], 'func-extra');
    }
    checkInlineBraceBody(ln, toks[0], '函数定义');

    return { k: 'funcDef', name: nameTok.v, nameCol: nameTok.col, params, retType, body: parseBodyOf(ln.indent, true), ...stmtSpan(ln) };
  };

  const findClose = (toks: Token[], openIdx: number): number => {
    let depth = 0;
    for (let k = openIdx; k < toks.length; k++) {
      if (toks[k].v === '(') depth++;
      else if (toks[k].v === ')') {
        depth--;
        if (depth === 0) return k;
      }
    }
    throw new ParseError('缺少右括号 )', toks[openIdx], 'paren');
  };

  const parseParams = (toks: Token[]): Param[] => {
    const out: Param[] = [];
    let idx = 0;
    while (idx < toks.length) {
      let type: TypeName | null = null;
      /* lazy 参数：`fn bool AND2(bool x, lazy bool y)` —— 调用处不求值，
       * 函数体每次读到 y 才按调用方的环境算一遍（by-name，和 Rust 内核一致）。 */
      let lazy = false;
      if (toks[idx]?.k === 'ident' && toks[idx].v === 'lazy' && toks[idx + 1]) {
        lazy = true;
        idx++;
      }
      if (toks[idx]?.k === 'ident' && TYPE_WORDS.has(toks[idx].v) && toks[idx + 1]?.k === 'ident') {
        type = (toks[idx].v === 'addr' ? 'ptr' : toks[idx].v) as TypeName;
        idx++;
      }
      const nameTok = toks[idx];
      if (!nameTok || nameTok.k !== 'ident') throw new ParseError('函数参数要写参数名', nameTok ?? toks[0], 'param');
      idx++;
      let def: Expr | null = null;
      if (toks[idx]?.v === '=') {
        idx++;
        const sub: Token[] = [];
        let depth = 0;
        while (idx < toks.length) {
          const t = toks[idx];
          if (t.v === '(' || t.v === '[' || t.v === '{') depth++;
          if (t.v === ')' || t.v === ']' || t.v === '}') depth--;
          if (depth === 0 && t.v === ',') break;
          sub.push(t);
          idx++;
        }
        if (!sub.length) throw new ParseError(`参数 ${nameTok.v} 的默认值为空`, nameTok, 'param-default');
        def = exprOf(sub);
      }
      out.push({ name: nameTok.v, type, def, lazy, line: nameTok.line, col: nameTok.col });
      if (toks[idx]?.v === ',') { idx++; continue; }
      break;
    }
    return out;
  };

  const parseClass = (ln: Line, toks: Token[]): Stmt => {
    i++;
    checkInlineBraceBody(ln, toks[0], 'class');
    const nameTok = toks[1];
    if (!nameTok || nameTok.k !== 'ident') throw new ParseError('class 后面要跟类名', toks[0], 'class');
    let base: string | null = null;
    if (toks[2]?.v === 'extends') {
      const b = toks[3];
      if (!b || b.k !== 'ident') throw new ParseError('extends 后面要跟父类名', toks[2], 'class');
      base = b.v;
    }

    const fields: FieldDecl[] = [];
    const methods: Stmt[] = [];

    while (i < lines.length && lines[i].indent > ln.indent) {
      const L = lines[i];
      if (L.skipped || L.isComment) { i++; continue; }
      const lt = tokensOf(L);
      if (!lt.length) { i++; continue; }
      const w = lt[0].v;
      if (lt[0].k === 'kw' && lt[0].v === 'function' || FUNC_WORDS.has(w)) {
        try {
          methods.push(parseFuncDef(L, lt));
        } catch (e) {
          i++;
          recover(L, e);
        }
        continue;
      }
      try {
        let cursor = 0;
        let type: TypeName | null = null;
        if (TYPE_WORDS.has(lt[0].v) && lt[1]?.k === 'ident') {
          type = (lt[0].v === 'addr' ? 'ptr' : lt[0].v) as TypeName;
          cursor = 1;
        }
        const fname = lt[cursor];
        if (!fname || fname.k !== 'ident') throw new ParseError('类体里只能写字段或方法', lt[0], 'class-body');
        cursor++;
        let init: Expr | null = null;
        if (lt[cursor]?.v === '=') init = exprOf(lt.slice(cursor + 1));
        else if (lt.length > cursor) throw new ParseError('字段初始化要写成「name = 值」', lt[cursor], 'class-field');
        fields.push({ name: fname.v, type, init, line: fname.line, col: fname.col });
        i++;
      } catch (e) {
        i++;
        recover(L, e);
      }
    }

    if (!fields.length && !methods.length) {
      diag('warning', `类 ${nameTok.v} 是空的（既没有字段也没有方法）`, stmtSpan(ln), 'empty-class');
    }
    return { k: 'classDef', name: nameTok.v, nameCol: nameTok.col, base, fields, methods, ...stmtSpan(ln) };
  };

  const body = parseBlock(0);

  /* 顶层语义体检：语法上合法、但写在这儿一定不是本意的情况。
   * 顶层 return 没有任何作用，与其静默吞掉，不如直接指出来。 */
  for (const s of body) {
    if (s.k === 'return') {
      diag('error', 'return 只能写在函数或方法里', { file, line: s.line, col: s.col, endLine: s.endLine, endCol: s.endCol }, 'stray-return');
    } else if (s.k === 'break' || s.k === 'continue') {
      diag('error', `${s.k === 'break' ? 'out / break' : 'balo / continue'} 只能写在循环里`, { file, line: s.line, col: s.col, endLine: s.endLine, endCol: s.endCol }, 'stray-jump');
    }
  }

  return { file, body, diagnostics };
}

/* ───────────────────────────── 指令近似建议 ───────────────────────────── */

const SUGGEST: Record<string, string> = {
  printer: 'print(…)', pri: 'print(…)', prnt: 'print(…)', pr: 'print(…)',
  ifo: 'if out(条件)', whl: 'while (条件)', wile: 'while (条件)',
  fnc: 'function name()', fnt: 'function name()', fun: 'function name()', funcion: 'function name()',
  intger: 'int x = 数字', strn: 'str x = "文本"', lst: 'list x', dct: 'dict x',
  forevr: 'forever', rep: 'repeat(n)', wate: 'wait 0.5', imprt: 'import "文件"',
  clas: 'class Name', classe: 'class Name', ne: 'new ClassName(…)', slf: 'self'
};

export function suggestFor(raw: string): string | null {
  const w = raw.trim().replace(/^[（(]+/, '').split(/[\s(（]/)[0];
  return SUGGEST[w] ?? null;
}
