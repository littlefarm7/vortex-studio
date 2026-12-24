// Trabalhos longos de referências, vídeos e motor. Ficam fora dos componentes para continuar
// visíveis quando o usuário troca de tela.
import { useSyncExternalStore } from "react";
import { errorMessage } from "./api";
import { working } from "./phone";

export interface Job {
  step: string;
  percent: number | null;
  error: string | null;
  running: boolean;
}

let jobs: Record<string, Job> = {};
const listeners = new Set<() => void>();

function set(id: string | number, job: Job) {
  jobs = { ...jobs, [id]: job };
  listeners.forEach((l) => l());
}

export function useJobs() {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    () => jobs,
  );
}

export function resetJobs() {
  jobs = {};
}

export async function startJob(id: string | number, first: string, work: (step: (s: string, percent?: number | null) => void) => Promise<unknown>) {
  if (jobs[id]?.running) return;
  set(id, { step: first, percent: null, error: null, running: true });
  working(true);
  try {
    await work((step, percent = null) => set(id, { step, percent, error: null, running: true }));
    set(id, { step: "", percent: null, error: null, running: false });
  } catch (e) {
    set(id, { step: "", percent: null, error: errorMessage(e), running: false });
  }
}
