import React, { useEffect, useState } from 'react';
import { api } from '../core/tauri';
import { IconImage } from '../ui/icons';

/* 图片预览页：png / jpg / webp / gif / bmp / svg 都能直接看，
 * 底部给「复制路径」「复制 cmo.image 调用」——CMO 里引用素材最常用的两步。 */

type Props = {
  path: string;
  name: string;
  /** 工程根目录，用来算相对路径（写进代码里更短更可移植） */
  projectDir?: string;
};

const IMG_EXT = /\.(png|jpe?g|webp|gif|bmp|svg|ico|avif)$/i;

export function isImageFile(name: string): boolean {
  return IMG_EXT.test(name);
}

/** 去掉工程根前缀，得到代码里该写的相对路径（统一正斜杠） */
export function relPath(path: string, projectDir?: string): string {
  const p = path.replace(/\\/g, '/');
  if (!projectDir) return p;
  const root = projectDir.replace(/\\/g, '/').replace(/\/+$/, '');
  return p.startsWith(root + '/') ? p.slice(root.length + 1) : p;
}

export function ImageView({ path, name, projectDir }: Props) {
  const [url, setUrl] = useState('');
  const [err, setErr] = useState('');
  const [bytes, setBytes] = useState(0);
  const [dim, setDim] = useState<{ w: number; h: number } | null>(null);
  const [fit, setFit] = useState(true);
  const [toast, setToast] = useState('');

  const rel = relPath(path, projectDir);

  useEffect(() => {
    let alive = true;
    setUrl('');
    setErr('');
    setDim(null);
    void (async () => {
      try {
        const r = await api.fsReadB64(path);
        if (!alive) return;
        setBytes(r.size);
        setUrl(`data:${r.mime};base64,${r.b64}`);
      } catch (e) {
        if (alive) setErr(String(e));
      }
    })();
    return () => { alive = false; };
  }, [path]);

  const copy = async (text: string, hint: string): Promise<void> => {
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      // 剪贴板被拒时退回旧接口（Tauri webview 里通常可用）
      const ta = document.createElement('textarea');
      ta.value = text;
      document.body.appendChild(ta);
      ta.select();
      document.execCommand('copy');
      ta.remove();
    }
    setToast(hint);
    window.setTimeout(() => setToast(''), 1600);
  };

  const sizeText = bytes ? `${(bytes / 1024).toFixed(bytes > 1024 * 512 ? 0 : 1)} KB` : '';

  return (
    <div className="imgview">
      <div className="imgview-head">
        <span className="imgview-name">
          <IconImage size={14} />
          {name}
        </span>
        {dim && <span className="imgview-meta">{dim.w} × {dim.h}</span>}
        {sizeText && <span className="imgview-meta">{sizeText}</span>}
        <span style={{ flex: 1 }} />
        <button className="cbtn ghost" onClick={() => setFit((v) => !v)}>
          {fit ? '实际大小' : '适应窗口'}
        </button>
        <button className="cbtn ghost" onClick={() => void copy(rel, '已复制相对路径')}>复制路径</button>
        <button
          className="cbtn"
          onClick={() => void copy(`cmo.image("${rel}", 0, 0)`, '已复制 cmo.image 调用')}
        >
          复制引用
        </button>
      </div>
      <div className={`imgview-body ${fit ? 'fit' : 'real'}`}>
        {err && <div className="imgview-err">{err}</div>}
        {!err && !url && <div className="imgview-err">正在解码…</div>}
        {url && (
          <img
            src={url}
            alt={name}
            draggable={false}
            onLoad={(e) => {
              const el = e.currentTarget;
              setDim({ w: el.naturalWidth, h: el.naturalHeight });
            }}
          />
        )}
      </div>
      <div className="imgview-foot">
        <span className="imgview-rel" title={path}>{rel}</span>
        {toast && <span className="imgview-toast">{toast}</span>}
      </div>
    </div>
  );
}
