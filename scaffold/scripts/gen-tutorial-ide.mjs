/* 生成教程的「工具链」两卷：
 *   copper_env/docs/tutorial-ide.json      →  scaffold/src/docs/tutorial-ide.ts   (IDE_CHAPTERS)
 *   copper_env/docs/tutorial-cogl.json     ┐
 *   copper_env/docs/tutorial-cogame2.json  ├→  scaffold/src/docs/tutorial-gfx.ts   (GFX_CHAPTERS)
 *   copper_env/docs/tutorial-cogame3.json  ┘
 * 同时把这些章节合并进 copper_env/docs/tutorial.json（去掉旧的 ide-* / cogl-* / g2-* / g3-* 后重排统计）
 *
 * 用法：node scripts/gen-tutorial-ide.mjs
 */
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const scaffold = resolve(here, '..');
const root = resolve(scaffold, '..');
const docs = join(root, 'copper_env', 'docs');

function load(name) {
  const file = join(docs, name);
  const data = JSON.parse(readFileSync(file, 'utf8'));
  const chapters = data.chapters ?? [];
  if (!Array.isArray(chapters) || chapters.length === 0) throw new Error(name + ' 里没有 chapters');
  const bad = chapters.filter(
    (c) => !c.id || !c.title || !Array.isArray(c.sections) || c.sections.length === 0
  );
  if (bad.length) throw new Error(name + ' 章节缺字段：' + bad.map((c) => c.id || c.title).join(', '));
  for (const c of chapters) {
    for (const s of c.sections) {
      if (!s.id || !s.title) throw new Error(name + ' 里 ' + c.id + ' 有节缺 id/title');
    }
  }
  return chapters;
}

function emit(file, exportName, chapters, source) {
  const body = JSON.stringify(chapters, null, 2);
  writeFileSync(
    join(scaffold, 'src', 'docs', file),
    `/* 由 scripts/gen-tutorial-ide.mjs 从 copper_env/docs/${source} 生成，勿手改。 */\n\n` +
      `import type { Chapter } from './tutorial';\n\n` +
      `export const ${exportName}: Chapter[] = ${body} as Chapter[];\n`,
    'utf8'
  );
}

const ide = load('tutorial-ide.json');
const cogl = load('tutorial-cogl.json');
const g2 = load('tutorial-cogame2.json');
const g3 = load('tutorial-cogame3.json');
const gfx = [...cogl, ...g2, ...g3];

emit('tutorial-ide.ts', 'IDE_CHAPTERS', ide, 'tutorial-ide.json');
emit('tutorial-gfx.ts', 'GFX_CHAPTERS', gfx, 'tutorial-cogl.json + tutorial-cogame2.json + tutorial-cogame3.json');

const envPath = join(docs, 'tutorial.json');
const env = JSON.parse(readFileSync(envPath, 'utf8'));
if (!Array.isArray(env.chapters)) throw new Error('tutorial.json 里没有 chapters');
const drop = (id) =>
  String(id).startsWith('ide-') ||
  String(id).startsWith('cogl-') ||
  String(id).startsWith('g2-') ||
  String(id).startsWith('g3-');
env.chapters = env.chapters.filter((c) => !drop(c.id)).concat(ide).concat(gfx);

const stats = { chapters: env.chapters.length, sections: 0, samples: 0 };
for (const c of env.chapters) {
  stats.sections += c.sections.length;
  for (const s of c.sections) stats.samples += Array.isArray(s.codes) ? s.codes.length : 0;
}
env.stats = stats;
writeFileSync(envPath, JSON.stringify(env, null, 2) + '\n', 'utf8');

console.log(`IDE ${ide.length} 章 / 图形 ${gfx.length} 章（COGL ${cogl.length} + COGAME2 ${g2.length} + COGAME3 ${g3.length}）`);
console.log(`tutorial.json 共 ${stats.chapters} 章 / ${stats.sections} 节 / ${stats.samples} 个示例`);
