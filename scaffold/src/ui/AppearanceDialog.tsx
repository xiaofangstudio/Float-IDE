import React, { useEffect, useRef, useState } from 'react';
import { NumberField } from './NumberField';
import {
  applyAppearance, DEFAULT_APPEARANCE, imageFileToDataUrl, isLegacyBg,
  loadAppearance, saveAppearance, toBgUrl, type Appearance
} from './appearance';

/* 外观设置。 */

export function AppearanceDialog({ onClose, embedded }: { onClose: () => void; embedded?: boolean }) {
  const [a, setA] = useState<Appearance>(() => loadAppearance());
  /* 必须在挂载时读：下面的 useEffect 会立刻把新值写回 localStorage。 */
  const [legacy] = useState<boolean>(() => {
    try {
      const raw = window.localStorage.getItem('float.appearance');
      return raw ? isLegacyBg((JSON.parse(raw) as { bg?: unknown }).bg) : false;
    } catch { return false; }
  });
  const [err, setErr] = useState('');
  const [busy, setBusy] = useState(false);
  const fileRef = useRef<HTMLInputElement>(null);

  useEffect(() => { applyAppearance(a); saveAppearance(a); }, [a]);

  const onFile = async (f: File | undefined): Promise<void> => {
    if (!f) return;
    setBusy(true);
    setErr('');
    try {
      const data = await imageFileToDataUrl(f);
      setA((prev) => ({ ...prev, bg: data }));
    } catch (e) {
      setErr('选图失败：' + String(e instanceof Error ? e.message : e));
    } finally {
      setBusy(false);
      if (fileRef.current) fileRef.current.value = '';
    }
  };

  return (
    <div className={embedded ? 'doc-embed settings-host' : 'mask'} onMouseDown={embedded ? undefined : onClose}>
      <div className={embedded ? 'doc-embed-inner settings-shell embedded appearance-shell' : 'dialog settings settings-shell appearance-shell'} onMouseDown={(e) => e.stopPropagation()}>
        <div className="dlg-head">
          <span>外观 · 自定义背景</span>
          <button className="iconbtn" onClick={onClose} title="关闭">✕</button>
        </div>

        <div className="dlg-body">
          <div
            className="bg-preview"
            style={a.bg ? { backgroundImage: `url("${toBgUrl(a.bg)}")` } : undefined}
          >
            {!a.bg && <span>还没有背景图</span>}
            <div className="bg-preview-veil" style={{ opacity: a.dim }} />
          </div>

          <input ref={fileRef} type="file" accept="image/png,image/jpeg,image/webp,image/bmp,image/gif"
            style={{ display: 'none' }} onChange={(e) => void onFile(e.target.files?.[0])} />

          <div className="dlg-row">
            <button className="btn primary" disabled={busy} onClick={() => fileRef.current?.click()}>
              {busy ? '处理中…' : '选择图片…'}
            </button>
            {a.bg && <button className="btn" onClick={() => setA({ ...a, bg: null })}>移除</button>}
            {a.bg && <span className="dlg-hint" style={{ margin: 0 }}>已设置背景图</span>}
          </div>

          <div className="dlg-slider">
            <span>图片浓度</span>
            <NumberField value={Math.round(a.opacity * 100)} min={10} max={100} suffix="%" width={64}
              onChange={(v) => setA({ ...a, opacity: v / 100 })} />
          </div>

          <div className="dlg-slider">
            <span>模糊</span>
            <NumberField value={a.blur} min={0} max={24} suffix="px" width={64}
              onChange={(v) => setA({ ...a, blur: v })} />
          </div>

          <div className="dlg-slider">
            <span>压暗</span>
            <NumberField value={Math.round(a.dim * 100)} min={0} max={90} suffix="%" width={64}
              onChange={(v) => setA({ ...a, dim: v / 100 })} />
          </div>

          {legacy && <p className="dlg-hint">旧版图片路径已失效，请重选</p>}
          {err && <div className="dlg-err">{err}</div>}
        </div>

        <div className="dlg-foot">
          <button className="btn" onClick={() => setA({ ...DEFAULT_APPEARANCE })}>恢复默认</button>
          <button className="btn primary" onClick={onClose}>完成</button>
        </div>
      </div>
    </div>
  );
}
