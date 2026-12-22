// Trabalhos longos por referência. Ficam fora dos componentes para continuar
// visíveis quando o usuário troca de tela.
import { useSyncExternalStore } from "react";
import { errorMessage } from "./api";

export interface Job {
  step: string;
  error: string | null;
  running: boolean;
}

let jobs: Record<number, Job> = {};
const listeners = new Set<() => void>();

function set(id: number, job: Job) {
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

export async function startJob(id: number, first: string, work: (step: (s: string) => void) => Promise<unknown>) {
  if (jobs[id]?.running) return;
  set(id, { step: first, error: null, running: true });
  try {
    await work((step) => set(id, { step, error: null, running: true }));
    set(id, { step: "", error: null, running: false });
  } catch (e) {
    set(id, { step: "", error: errorMessage(e), running: false });
  }
}
