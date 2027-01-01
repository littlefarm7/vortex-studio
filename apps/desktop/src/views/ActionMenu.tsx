import type { ReactNode } from "react";

/** Menu de três pontos usado nas listas. O botão direito abre o mesmo menu. */
export function ActionMenu({ label = "Mais ações", children }: { label?: string; children: ReactNode }) {
  return (
    <details className="action-menu" onContextMenu={(e) => { e.preventDefault(); e.currentTarget.open = true; }}>
      <summary className="button" aria-label={label} title={label}>⋯</summary>
      <div className="action-menu-list" role="menu">{children}</div>
    </details>
  );
}

export function MenuItem({ onSelect, disabled, children, danger }: {
  onSelect: () => void;
  disabled?: boolean;
  children: ReactNode;
  danger?: boolean;
}) {
  return (
    <button
      type="button"
      role="menuitem"
      className={danger ? "menu-item danger" : "menu-item"}
      disabled={disabled}
      onClick={(e) => {
        const details = e.currentTarget.closest("details");
        if (details) details.open = false;
        onSelect();
      }}
    >
      {children}
    </button>
  );
}
