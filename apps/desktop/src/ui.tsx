import { useState, type ReactNode } from "react";
import { errorMessage, type FolderStatus } from "./api";

export function Page({ title, actions, children }: {
  title: string;
  actions?: ReactNode;
  children: ReactNode;
}) {
  return (
    <div className="page">
      <header className="page-head">
        <h1>{title}</h1>
        {actions && <div className="actions">{actions}</div>}
      </header>
      {children}
    </div>
  );
}

export function ErrorNote({ message }: { message: string | null }) {
  return message ? <p className="error" role="alert">{message}</p> : null;
}

/** Executa uma ação, impede clique duplo e guarda a mensagem de erro. */
export function useAction() {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  async function run(action: () => Promise<unknown>) {
    setBusy(true);
    setError(null);
    try {
      await action();
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  }
  return { busy, error, run };
}

export const FOLDER_STATUS: Record<FolderStatus, string> = {
  available: "Pasta disponível",
  missing: "Pasta não encontrada",
  not_writable: "Pasta sem permissão de gravação",
  mismatch: "A pasta não pertence a este canal",
};

export function FolderState({ status }: { status: FolderStatus }) {
  return <span className={status === "available" ? "state ok" : "state bad"}>{FOLDER_STATUS[status]}</span>;
}

export const formatDate = (ms: number) =>
  new Date(ms).toLocaleString("pt-BR", { dateStyle: "medium", timeStyle: "short" });

export const videoNumber = (n: number) => String(n).padStart(3, "0");

export const number = (v: number, digits = 1) => v.toLocaleString("pt-BR", { maximumFractionDigits: digits });
