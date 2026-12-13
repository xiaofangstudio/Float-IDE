/* 手机版代码编辑器：CodeMirror 6 的最小组合。
 *
 * 为什么不用 Monaco：手机包里 Monaco 3.8MB，还有 worker，装上去就是 40MB 起；
 * CM6 这一套（state/view/language/commands/autocomplete）压完不到 500KB。
 *
 * 语法高亮用 StreamLanguage 手写 tokenizer：Copper 的关键字/内置函数都在这里，
 * 不依赖 lezer 语法文件，改语言时只改这两个集合。 */

import { useEffect, useImperativeHandle, useRef, forwardRef } from 'react';
import { Compartment, EditorState, StateEffect, StateField, type Extension } from '@codemirror/state';
import {
  Decoration,
  EditorView,
  drawSelection,
  highlightActiveLine,
  keymap,
  lineNumbers,
  type DecorationSet,
} from '@codemirror/view';
import { StreamLanguage, indentOnInput, indentUnit, syntaxHighlighting, HighlightStyle } from '@codemirror/language';
import { defaultKeymap, history, historyKeymap, indentLess, indentMore, indentWithTab, redo, undo } from '@codemirror/commands';
import { autocompletion, closeBrackets, closeBracketsKeymap, type CompletionContext } from '@codemirror/autocomplete';
import { tags } from '@lezer/highlight';
import { indentationMarkers } from '@replit/codemirror-indentation-markers';

/* ── Copper 词法 ── */

const KEYWORDS = new Set([
  'print', 'ask', 'ans',
  'if', 'elif', 'else', 'while', 'for', 'in', 'break', 'continue',
  'func', 'fn', 'class', 'return', 'import', 'from', 'as',
  'try', 'catch', 'throw', 'new', 'this', 'and', 'or', 'not',
  'true', 'false', 'null',
  'str', 'int', 'float', 'bool', 'list', 'dict',
]);

const BUILTINS = new Set([
  'len', 'range', 'str', 'int', 'float', 'bool',
  'strlen', 'substr', 'char', 'charcode', 'charfrom',
  'upper', 'lower', 'trim', 'split', 'join', 'find', 'replace',
  'abs', 'min', 'max', 'sqrt', 'floor', 'ceil', 'round',
  'push', 'pop', 'keys', 'values', 'type', 'time', 'sleep',
  'random', 'randint', 'choice',
]);

const copper = StreamLanguage.define<null>({
  name: 'copper',
  token(stream) {
    if (stream.eatSpace()) return null;

    // 注释：// 行注释、/* 块注释 */
    if (stream.match('//')) { stream.skipToEnd(); return 'comment'; }
    if (stream.match('/*')) {
      while (!stream.eol()) {
        if (stream.match('*/')) break;
        stream.next();
      }
      return 'comment';
    }

    // 字符串："..."、'...'（含中文引号）
    if (stream.match(/^"(?:[^"\\]|\\.)*"?/) || stream.match(/^'(?:[^'\\]|\\.)*'?/)) return 'string';

    // 数字：12、3.5、0x1f
    if (stream.match(/^0x[0-9a-fA-F]+/) || stream.match(/^\d+(?:\.\d+)?/)) return 'number';

    // 标识符 / 关键字（允许中文名）
    if (stream.match(/^[A-Za-z_\u4e00-\u9fa5][\w\u4e00-\u9fa5]*/)) {
      const w = String(stream.current());
      if (KEYWORDS.has(w)) return 'keyword';
      if (BUILTINS.has(w)) return 'builtin';
      return 'variableName';
    }

    // 运算符与括号
    if (stream.match(/^[+\-*/%=!<>&|^~?:.]+/)) return 'operator';
    if (stream.match(/^[(){}[\]]/)) return 'bracket';

    stream.next();
    return null;
  },
});

/* ── 配色（浅色，跟手机界面一致） ── */

const lightTheme = HighlightStyle.define([
  { tag: tags.keyword, color: '#1567c6', fontWeight: '600' },
  { tag: tags.string, color: '#0b7a52' },
  { tag: tags.number, color: '#b25c00' },
  { tag: tags.comment, color: '#8a99ab', fontStyle: 'italic' },
  { tag: tags.variableName, color: '#14202e' },
  { tag: tags.operator, color: '#5b6b7d' },
  { tag: tags.bracket, color: '#5b6b7d' },
  { tag: tags.special(tags.variableName), color: '#7b4bc4' },
  { tag: tags.atom, color: '#b25c00' },
  { tag: tags.bool, color: '#b25c00' },
  { tag: tags.null, color: '#b25c00' },
]);

const editorTheme = EditorView.theme({
  '&': { height: '100%', fontSize: 'inherit', color: '#14202e', backgroundColor: 'transparent' },
  '.cm-scroller': {
    fontFamily: '"JetBrains Mono","Cascadia Code",Consolas,"Sarasa Mono SC",monospace',
    lineHeight: '1.62',
    overflow: 'auto',
  },
  '.cm-content': { padding: '8px 0 80px', caretColor: '#1567c6' },
  '.cm-line': { padding: '0 10px 0 6px' },
  '.cm-gutters': {
    backgroundColor: 'transparent',
    border: 'none',
    color: '#a9b6c6',
    minWidth: '34px',
  },
  '.cm-lineNumbers .cm-gutterElement': { padding: '0 6px 0 8px', fontSize: '0.92em' },
  '.cm-activeLine': { backgroundColor: 'rgba(21,103,198,0.05)' },
  '.cm-activeLineGutter': { backgroundColor: 'transparent', color: '#1567c6' },
  '&.cm-focused': { outline: 'none' },
  '.cm-selectionBackground, &.cm-focused .cm-selectionBackground, ::selection': {
    backgroundColor: 'rgba(21,103,198,0.18)',
  },
  '.cm-cursor, .cm-dropCursor': { borderLeftColor: '#1567c6', borderLeftWidth: '2px' },
  '.cm-tooltip': {
    border: '1px solid #c4d0e0',
    borderRadius: '10px',
    boxShadow: '0 8px 24px rgba(20,32,46,0.16)',
    overflow: 'hidden',
  },
  '.cm-tooltip-autocomplete ul li[aria-selected]': { background: '#e8f1fc', color: '#14202e' },
  '.cm-tooltip-autocomplete ul li': { padding: '8px 12px', fontSize: '13px' },
});

const darkHighlight = HighlightStyle.define([
  { tag: tags.keyword, color: '#6cb0ff', fontWeight: '600' },
  { tag: tags.string, color: '#7fd1a3' },
  { tag: tags.number, color: '#f0b072' },
  { tag: tags.comment, color: '#6b7f95', fontStyle: 'italic' },
  { tag: tags.variableName, color: '#dbe6f2' },
  { tag: tags.operator, color: '#93a6bb' },
  { tag: tags.bracket, color: '#93a6bb' },
  { tag: tags.special(tags.variableName), color: '#c7a2ff' },
  { tag: tags.atom, color: '#f0b072' },
  { tag: tags.bool, color: '#f0b072' },
  { tag: tags.null, color: '#f0b072' },
]);

const darkTheme = EditorView.theme({
  '&': { height: '100%', fontSize: 'inherit', color: '#dbe6f2', backgroundColor: 'transparent' },
  '.cm-scroller': {
    fontFamily: '"JetBrains Mono","Cascadia Code",Consolas,"Sarasa Mono SC",monospace',
    lineHeight: '1.62',
    overflow: 'auto',
  },
  '.cm-content': { padding: '8px 0 80px', caretColor: '#6cb0ff' },
  '.cm-line': { padding: '0 10px 0 6px' },
  '.cm-gutters': { backgroundColor: 'transparent', border: 'none', color: '#5c7086', minWidth: '34px' },
  '.cm-lineNumbers .cm-gutterElement': { padding: '0 6px 0 8px', fontSize: '0.92em' },
  '.cm-activeLine': { backgroundColor: 'rgba(108,176,255,0.07)' },
  '.cm-activeLineGutter': { backgroundColor: 'transparent', color: '#6cb0ff' },
  '&.cm-focused': { outline: 'none' },
  '.cm-selectionBackground, &.cm-focused .cm-selectionBackground, ::selection': {
    backgroundColor: 'rgba(108,176,255,0.26)',
  },
  '.cm-cursor, .cm-dropCursor': { borderLeftColor: '#6cb0ff', borderLeftWidth: '2px' },
  '.cm-tooltip': {
    border: '1px solid #2c3b4d',
    borderRadius: '10px',
    backgroundColor: '#16202c',
    boxShadow: '0 8px 24px rgba(0,0,0,0.4)',
    overflow: 'hidden',
  },
  '.cm-tooltip-autocomplete ul li[aria-selected]': { background: '#24374c', color: '#e8f1fc' },
  '.cm-tooltip-autocomplete ul li': { padding: '8px 12px', fontSize: '13px' },
}, { dark: true });

/* 报错行闪烁：跳过去以后整行底色亮一下，2.4 秒自己消 */
const flashLine = StateEffect.define<number | null>();

const flashField = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(deco, tr) {
    deco = deco.map(tr.changes);
    for (const e of tr.effects) {
      if (!e.is(flashLine)) continue;
      if (e.value == null) {
        deco = Decoration.none;
      } else {
        const n = Math.min(Math.max(1, e.value), tr.state.doc.lines);
        const line = tr.state.doc.line(n);
        deco = Decoration.set([Decoration.line({ class: 'cm-flash-line' }).range(line.from)]);
      }
    }
    return deco;
  },
  provide: (f) => EditorView.decorations.from(f),
});

const flashStyle = EditorView.baseTheme({
  '.cm-flash-line': { backgroundColor: 'rgba(214,64,58,0.14)', transition: 'background-color .25s' },
});

/* 补全：关键字 + 内置 + 本文档里出现过的标识符，纯本地，不联网 */
function copperCompletions(ctx: CompletionContext) {
  const word = ctx.matchBefore(/[\w\u4e00-\u9fa5]+/);
  if (!word && !ctx.explicit) return null;
  const from = word ? word.from : ctx.pos;
  const typed = word ? word.text : '';
  if (!typed && !ctx.explicit) return null;

  const seen = new Set<string>();
  const doc = ctx.state.doc.toString();
  for (const m of doc.matchAll(/[A-Za-z_\u4e00-\u9fa5][\w\u4e00-\u9fa5]*/g)) {
    const w = m[0];
    if (w.length > 1) seen.add(w);
  }
  const options: { label: string; type: string; detail?: string }[] = [];
  for (const k of KEYWORDS) options.push({ label: k, type: 'keyword' });
  for (const b of BUILTINS) options.push({ label: b, type: 'function', detail: '内置' });
  for (const s of seen) {
    if (KEYWORDS.has(s) || BUILTINS.has(s)) continue;
    options.push({ label: s, type: 'variable' });
  }
  return { from, options, validFor: /^[\w\u4e00-\u9fa5]*$/ };
}

/** 回车带着上一行缩进；上一行以 : 、( 、[ 、{ 结尾就再进一级 */
function smartNewline(view: EditorView): boolean {
  const { state } = view;
  const sel = state.selection.main;
  if (!sel.empty) return false;
  const line = state.doc.lineAt(sel.head);
  if (state.sliceDoc(sel.head, line.to).trim() !== '') return false;
  const before = state.sliceDoc(line.from, sel.head);
  const indent = /^[ \t]*/.exec(before)?.[0] ?? '';
  const deeper = /[({:]\s*$/.test(before) || /^(else|try|catch)\s*$/.test(before.trim());
  const insert = '\n' + indent + (deeper ? '    ' : '');
  view.dispatch({
    changes: { from: sel.head, to: sel.head, insert },
    selection: { anchor: sel.head + insert.length },
    scrollIntoView: true,
    userEvent: 'input',
  });
  return true;
}

export type CodeEditorHandle = {
  insert: (text: string) => void;
  focus: () => void;
  jumpToLine: (line: number) => void;
  getValue: () => string;
  undo: () => void;
  redo: () => void;
  /** 从光标往后（或往前）找，命中就选中并滚过去；没有就返回 false */
  findNext: (text: string, backwards?: boolean) => boolean;
  /** 当前选区正好等于 text 时替换掉，返回 true */
  replaceSelection: (text: string, withText: string) => boolean;
  selectedText: () => string;
  getCursor: () => number;
  setCursor: (pos: number) => void;
  /** 当前行（或选区覆盖的行）前面加/去 // */
  toggleComment: () => void;
  indentMore: () => void;
  indentLess: () => void;
  selectAll: () => void;
};

type Props = {
  value: string;
  onChange: (v: string) => void;
  fontSize?: number;
  readOnly?: boolean;
  dark?: boolean;
};

export const CodeEditor = forwardRef<CodeEditorHandle, Props>(function CodeEditor(
  { value, onChange, fontSize = 13.5, readOnly = false, dark = false }: Props,
  ref,
) {
  const host = useRef<HTMLDivElement | null>(null);
  const viewRef = useRef<EditorView | null>(null);
  const onChangeRef = useRef(onChange);
  onChangeRef.current = onChange;
  const themeComp = useRef(new Compartment()).current;
  const darkRef = useRef(dark);
  darkRef.current = dark;

  const themeExt = (d: boolean): Extension =>
    d ? [darkTheme, syntaxHighlighting(darkHighlight)] : [editorTheme, syntaxHighlighting(lightTheme)];

  useImperativeHandle(ref, () => ({
    insert: (text: string) => {
      const v = viewRef.current;
      if (!v) return;
      const { from, to } = v.state.selection.main;
      v.dispatch({ changes: { from, to, insert: text }, selection: { anchor: from + text.length } });
      v.focus();
    },
    focus: () => viewRef.current?.focus(),
    getValue: () => viewRef.current?.state.doc.toString() ?? '',
    undo: () => { const v = viewRef.current; if (v) undo(v); },
    redo: () => { const v = viewRef.current; if (v) redo(v); },
    selectedText: () => {
      const v = viewRef.current;
      if (!v) return '';
      const { from, to } = v.state.selection.main;
      return v.state.doc.sliceString(from, to);
    },
    getCursor: () => viewRef.current?.state.selection.main.head ?? 0,
    selectAll: () => {
      const v = viewRef.current;
      if (!v) return;
      v.dispatch({ selection: { anchor: 0, head: v.state.doc.length } });
      v.focus();
    },
    setCursor: (pos: number) => {
      const v = viewRef.current;
      if (!v) return;
      const p = Math.min(Math.max(0, pos), v.state.doc.length);
      v.dispatch({ selection: { anchor: p }, effects: EditorView.scrollIntoView(p, { y: 'nearest' }) });
    },
    toggleComment: () => {
      const v = viewRef.current;
      if (!v) return;      const { from, to } = v.state.selection.main;
      const startLine = v.state.doc.lineAt(from).number;
      const endLine = v.state.doc.lineAt(to).number;
      const changes: { from: number; to: number; insert: string }[] = [];
      let allCommented = true;
      for (let n = startLine; n <= endLine; n += 1) {
        const line = v.state.doc.line(n);
        if (!/^\s*\/\//.test(line.text)) { allCommented = false; break; }
      }
      for (let n = startLine; n <= endLine; n += 1) {
        const line = v.state.doc.line(n);
        if (allCommented) {
          const m = /^(\s*)\/\/ ?/.exec(line.text);
          if (m) changes.push({ from: line.from + m[1].length, to: line.from + m[0].length, insert: '' });
        } else {
          const indent = /^\s*/.exec(line.text)?.[0].length ?? 0;
          changes.push({ from: line.from + indent, to: line.from + indent, insert: '// ' });
        }
      }
      if (changes.length) v.dispatch({ changes });
    },
    indentMore: () => { const v = viewRef.current; if (v) { indentMore(v); v.focus(); } },
    indentLess: () => { const v = viewRef.current; if (v) { indentLess(v); v.focus(); } },
    replaceSelection: (text: string, withText: string) => {
      const v = viewRef.current;
      if (!v) return false;
      const { from, to } = v.state.selection.main;
      if (v.state.doc.sliceString(from, to) !== text) return false;
      v.dispatch({ changes: { from, to, insert: withText }, selection: { anchor: from + withText.length } });
      return true;
    },
    findNext: (text: string, backwards = false) => {
      const v = viewRef.current;
      if (!v || !text) return false;
      const doc = v.state.doc.toString();
      const cur = v.state.selection.main;
      let idx = -1;
      if (backwards) {
        const before = doc.slice(0, cur.from);
        idx = before.lastIndexOf(text);
        if (idx < 0) idx = doc.lastIndexOf(text, doc.length - 1);
        if (idx >= 0 && idx >= cur.from) idx = doc.lastIndexOf(text, cur.from - 1);
      } else {
        idx = doc.indexOf(text, cur.to);
        if (idx < 0) idx = doc.indexOf(text);
      }
      if (idx < 0) return false;
      v.dispatch({
        selection: { anchor: idx, head: idx + text.length },
        effects: EditorView.scrollIntoView(idx, { y: 'center' }),
      });
      return true;
    },
    jumpToLine: (line: number) => {
      const v = viewRef.current;
      if (!v) return;
      const n = Math.min(Math.max(1, line), v.state.doc.lines);
      const pos = v.state.doc.line(n).from;
      v.dispatch({
        selection: { anchor: pos, head: v.state.doc.line(n).to },
        effects: [EditorView.scrollIntoView(pos, { y: 'center' }), flashLine.of(n)],
      });
      window.setTimeout(() => { viewRef.current?.dispatch({ effects: flashLine.of(null) }); }, 2400);
    },
  }), []);

  useEffect(() => {
    if (!host.current) return;
    const extensions: Extension[] = [
      lineNumbers(),
      history(),
      drawSelection(),
      highlightActiveLine(),
      closeBrackets(),
      ...indentationMarkers({
        highlightActiveBlock: true,
        hideFirstIndent: true,
        markerType: 'codeOnly',
        thickness: 1,
        activeThickness: 2,
        colors: {
          light: '#dbe4ef',
          dark: '#22303f',
          activeLight: '#a8c4e4',
          activeDark: '#3f6b9a',
        },
      }),
      autocompletion({ override: [copperCompletions], activateOnTyping: true, maxRenderedOptions: 24 }),
      keymap.of([{ key: 'Enter', run: smartNewline }, ...closeBracketsKeymap, ...defaultKeymap, ...historyKeymap, indentWithTab]),
      indentOnInput(),
      indentUnit.of('    '),
      copper,
      themeComp.of(themeExt(darkRef.current)),
      flashField,
      flashStyle,
      EditorView.lineWrapping,
      EditorView.contentAttributes.of({
        autocapitalize: 'off',
        autocorrect: 'off',
        spellcheck: 'false',
        enterkeyhint: 'enter',
      }),
      EditorState.readOnly.of(readOnly),
      EditorView.updateListener.of((u) => {
        if (u.docChanged) onChangeRef.current(u.state.doc.toString());
      }),
    ];
    const view = new EditorView({
      state: EditorState.create({ doc: value, extensions }),
      parent: host.current,
    });
    viewRef.current = view;

    /* 键盘顶起来后可视区变矮：把光标那行重新滚进视野 */
    const vv = window.visualViewport;
    const keepCaretVisible = () => {
      const v = viewRef.current;
      if (!v) return;
      const head = v.state.selection.main.head;
      v.dispatch({ effects: EditorView.scrollIntoView(head, { y: 'nearest' }) });
    };
    vv?.addEventListener('resize', keepCaretVisible);

    return () => {
      vv?.removeEventListener('resize', keepCaretVisible);
      view.destroy();
      viewRef.current = null;
    };
    // 只在挂载时建一次；外部换文件走下面的 value 同步
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  /* 深色/浅色切换：只重配主题，不重建编辑器（重建会丢撤销栈） */
  useEffect(() => {
    const v = viewRef.current;
    if (!v) return;
    v.dispatch({ effects: themeComp.reconfigure(themeExt(dark)) });
  }, [dark, themeComp]);

  /* 外部换文件 / 切工程：整篇替换（自己打字时 value 与 doc 已经一致，不会触发） */
  useEffect(() => {
    const v = viewRef.current;
    if (!v) return;
    const cur = v.state.doc.toString();
    if (cur === value) return;
    v.dispatch({ changes: { from: 0, to: cur.length, insert: value } });
  }, [value]);

  /* 字号：直接改容器，CM 内部 font-size: inherit */
  return <div className="m-cm" ref={host} style={{ fontSize: `${fontSize}px` }} />;
});
