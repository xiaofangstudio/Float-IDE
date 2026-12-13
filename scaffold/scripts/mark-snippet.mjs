/* 给教程代码块打「片段」标记：
 * 没有 import 语句、或引用了外部资源（res/…）的代码块，不能单独跑，
 * 加 snippet: true 让学习中心不给「运行」按钮——避免点了就报错。
 *
 * 用法：node scripts/mark-snippet.mjs
 */
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..', '..');
const docs = join(root, 'copper_env', 'docs');

const files = ['tutorial-cogl.json', 'tutorial-cogame2.json', 'tutorial-cogame3.json'];
let marked = 0;
let total = 0;

for (const f of files) {
  const path = join(docs, f);
  const data = JSON.parse(readFileSync(path, 'utf8'));
  for (const ch of data.chapters) {
    for (const sec of ch.sections) {
      for (const code of sec.codes ?? []) {
        if (code.lang !== 'copper') continue;
        total += 1;
        const needImport = !/(^|\n)\s*import\s+[a-z_]/i.test(code.code);
        const needRes = /res\//.test(code.code);
        if (needImport || needRes) {
          code.snippet = true;
          marked += 1;
        } else {
          delete code.snippet;
        }
      }
    }
  }
  writeFileSync(path, JSON.stringify(data, null, 2) + '\n', 'utf8');
  console.log(`${f} 已更新`);
}

console.log(`代码块 ${total} 个，标为片段 ${marked} 个，可运行 ${total - marked} 个`);
