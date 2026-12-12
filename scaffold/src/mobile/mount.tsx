/* 手机界面单独入口：给 Android 壳和浏览器预览共用。
 * 刻意不 import App / Monaco —— 手机版不需要桌面那套编辑器，省下来的体积和启动时间都是真金白银。 */

import React from 'react';
import { createRoot } from 'react-dom/client';
import { MobileIDE } from './MobileIDE';
import './mobile.css';

export function mountMobile(el: HTMLElement): void {
  createRoot(el).render(
    <React.StrictMode>
      <MobileIDE />
    </React.StrictMode>
  );
}
