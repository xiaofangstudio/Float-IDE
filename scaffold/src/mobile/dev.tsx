/* 浏览器里预览手机界面：`npm run dev` 后打开 /mobile.html
 * 真机走 main.tsx → mountMobile()，两边同一套组件。 */

import { createRoot } from 'react-dom/client';
import { StrictMode } from 'react';
import { MobileIDE } from './MobileIDE';
import './mobile.css';

const el = document.getElementById('root');
if (el) {
  createRoot(el).render(
    <StrictMode>
      <MobileIDE />
    </StrictMode>
  );
}
