import { isPhone } from "../phone";
import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";

/** Botão que abre um pequeno painel. Fecha ao clicar fora ou com Esc. */
export function Menu({ label, name, children }: { label: ReactNode; name: string; children: ReactNode }) {
  const box = useRef<HTMLDetailsElement>(null);
  // O conteúdo só é montado na primeira vez que o menu abre.
  const [opened, setOpened] = useState(false);
  useEffect(() => {
    const close = (e: Event) => {
      const inside = e.target instanceof Node && box.current?.contains(e.target);
      if (box.current?.open && (!inside || (e as { key?: string }).key === "Escape")) box.current.open = false;
    };
    const key = (e: globalThis.KeyboardEvent) => e.key === "Escape" && close(e);
    document.addEventListener("pointerdown", close);
    document.addEventListener("keydown", key);
    return () => {
      document.removeEventListener("pointerdown", close);
      document.removeEventListener("keydown", key);
    };
  }, []);
  return (
    <details className="menu" ref={box} onToggle={() => setOpened(true)}>
      <summary aria-label={name}>{label}<svg viewBox="0 0 10 6" aria-hidden="true"><path d="M1 1l4 4 4-4" /></svg></summary>
      {opened && <div className="menu-panel">{children}</div>}
    </details>
  );
}

/** Lista de opções de um menu, uma por vez. */
export function Choices<T extends string | number>({ name, options, value, onChange }: {
  name: string;
  options: { id: T; name: string; about?: string; disabled?: boolean }[];
  value: T;
  onChange: (id: T) => void;
}) {
  return (
    <div role="radiogroup" aria-label={name} className="choices">
      {options.map((o) => (
        <label key={o.id} className={o.disabled ? "choice off" : "choice"}>
          <input type="radio" name={name} checked={o.id === value} disabled={o.disabled} onChange={() => onChange(o.id)} />
          <span><strong>{o.name}</strong>{o.about && <small>{o.about}</small>}</span>
        </label>
      ))}
    </div>
  );
}

/** Caixa de texto com os controles embaixo e o botão redondo de enviar. */
export function Composer({ value, onChange, onSubmit, onStop, running, disabled, label, placeholder, rows, children }: {
  value: string;
  onChange: (text: string) => void;
  onSubmit: () => void;
  onStop: () => void;
  running: boolean;
  disabled: boolean;
  label: string;
  placeholder: string;
  rows: number;
  children?: ReactNode;
}) {
  const area = useRef<HTMLTextAreaElement>(null);
  // Cresce com o texto, até um limite do CSS.
  useEffect(() => {
    const el = area.current;
    if (!el) return;
    el.style.height = "auto";
    el.style.height = `${el.scrollHeight}px`;
  }, [value]);
  const key = (e: KeyboardEvent) => {
    // No teclado do celular, Enter pula a linha: o envio é pelo botão.
    if (!isPhone && e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
      e.preventDefault();
      if (!disabled) onSubmit();
    }
  };
  return (
    <form
      className="composer"
      onSubmit={(e) => {
        e.preventDefault();
        if (!disabled) onSubmit();
      }}
    >
      <textarea ref={area} aria-label={label} rows={rows} value={value} placeholder={placeholder} onChange={(e) => onChange(e.target.value)} onKeyDown={key} />
      <div className="composer-bar">
        <div className="composer-options">{children}</div>
        {running && !value.trim() ? (
          <button type="button" className="round" aria-label="Parar" title="Parar" onClick={onStop}>
            <svg viewBox="0 0 16 16" aria-hidden="true"><rect x="4" y="4" width="8" height="8" rx="1.5" /></svg>
          </button>
        ) : (
          <button className="round" aria-label="Enviar" title="Enviar" disabled={disabled}>
            <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 13V3.5M3.8 7.6L8 3.4l4.2 4.2" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" /></svg>
          </button>
        )}
      </div>
    </form>
  );
}
