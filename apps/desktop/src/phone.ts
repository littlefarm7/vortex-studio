// No celular, a mesma interface roda no aplicativo Android. O que muda está aqui:
// escolher arquivos, salvar e compartilhar.
import { useSyncExternalStore } from "react";

export interface FolderItem {
  nome: string;
  caminho: string;
  pasta: boolean;
}

interface Bridge {
  enviar: (file: File) => Promise<string>;
  pastas: (caminho: string) => Promise<{ caminho: string; acima: string | null; itens: FolderItem[] }>;
}

/** Funções do aplicativo Android. */
interface Android {
  salvar: (url: string, name: string) => void;
  compartilhar: (url: string, name: string) => void;
  trabalhando: (on: boolean) => void;
  abrir: (url: string) => void;
}

const host = window as unknown as { VORTEX_CELULAR?: Bridge; VortexAndroid?: Android };
export const isPhone = host.VORTEX_CELULAR !== undefined;
export const bridge = host.VORTEX_CELULAR;

export interface Ask {
  title: string;
  /** Vazio: escolher uma pasta do computador. */
  extensions: string[];
  multiple: boolean;
  start: string;
  done: (paths: string[]) => void;
}

let asking: Ask | null = null;
const listeners = new Set<() => void>();

function set(next: Ask | null) {
  asking = next;
  listeners.forEach((l) => l());
}

export const useAsk = () =>
  useSyncExternalStore((l) => (listeners.add(l), () => listeners.delete(l)), () => asking);

/** Abre a escolha de arquivos ou pasta e espera a decisão. */
export function choose(ask: Omit<Ask, "done">): Promise<string[]> {
  asking?.done([]);
  return new Promise((resolve) =>
    set({
      ...ask,
      done: (paths) => {
        set(null);
        resolve(paths);
      },
    }),
  );
}

/** Avisa o Android para acompanhar o trabalho com o aplicativo fechado. */
export const working = (on: boolean) => host.VortexAndroid?.trabalhando(on);

/** Abre uma página no navegador do celular. */
export function openPage(url: string) {
  if (host.VortexAndroid) host.VortexAndroid.abrir(url);
  else window.open(url, "_blank", "noopener");
}

export function save(url: string, name: string) {
  if (host.VortexAndroid) host.VortexAndroid.salvar(url, name);
  else Object.assign(document.createElement("a"), { href: url, download: name }).click();
}

export const canShare = host.VortexAndroid !== undefined;
export const share = (url: string, name: string) => host.VortexAndroid?.compartilhar(url, name);
