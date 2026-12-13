import React, { useRef, useState } from 'react';

/* 数值框：按住左右拖调值，单击输入。 */
export function NumberField({
  value, min, max, step = 1, suffix = '', width = 62, onChange,
}: {
  value: number;
  min: number;
  max: number;
  step?: number;
  suffix?: string;
  width?: number;
  onChange: (v: number) => void;
}) {
  const [editing, setEditing] = useState(false);
  const [text, setText] = useState('');
  const drag = useRef<{ x: number; v: number; moved: boolean } | null>(null);

  const clamp = (n: number) => Math.min(max, Math.max(min, n));
  const snap = (n: number) => Number((Math.round(n / step) * step).toFixed(4));

  if (editing) {
    const commit = () => {
      const n = parseFloat(text);
      if (!Number.isNaN(n)) onChange(clamp(snap(n)));
      setEditing(false);
    };
    return (
      <input
        className="numfield is-input"
        autoFocus
        style={{ width }}
        value={text}
        onChange={(e) => setText(e.target.value)}
        onBlur={commit}
        onKeyDown={(e) => {
          if (e.key === 'Enter') commit();
          if (e.key === 'Escape') setEditing(false);
        }}
      />
    );
  }

  return (
    <span
      className="numfield"
      style={{ width }}
      onPointerDown={(e) => {
        (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
        drag.current = { x: e.clientX, v: value, moved: false };
      }}
      onPointerMove={(e) => {
        const d = drag.current;
        if (!d) return;
        const dx = e.clientX - d.x;
        if (Math.abs(dx) > 2) d.moved = true;
        if (d.moved) onChange(clamp(snap(d.v + dx * step)));
      }}
      onPointerUp={() => {
        const d = drag.current;
        drag.current = null;
        if (d && !d.moved) {
          setText(String(value));
          setEditing(true);
        }
      }}
      onPointerCancel={() => { drag.current = null; }}
    >
      {value}{suffix}
    </span>
  );
}
