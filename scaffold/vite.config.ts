import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import { resolve } from 'node:path';

// 主界面构建。手机版与桌面版共用同一份 dist（index.html 按 UA 分流）。
// emptyOutDir 必须开着：dist 会被编进 Android 的 .so，残留旧 hash 文件会让包直接涨几十兆。
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 1430, strictPort: true, host: '127.0.0.1' },
  build: {
    target: 'es2020',
    chunkSizeWarningLimit: 9000,
    emptyOutDir: true,
    outDir: 'dist',
    rollupOptions: {
      // 手机版单独一页：Android 壳里 index.html 会按 UA 走手机界面，
      // mobile.html 留给浏览器看效果 / 以后做 PWA。
      input: {
        main: resolve(__dirname, 'index.html'),
        mobile: resolve(__dirname, 'mobile.html'),
      },
    },
  },
});
