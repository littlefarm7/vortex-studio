import { canShare, isPhone, save, share } from "../phone";

/** No celular: guardar no aparelho e mandar para outros aplicativos. */
export function FileActions({ url, name }: { url: string | null; name: string }) {
  if (!isPhone || !url) return null;
  return (
    <>
      <button className="button primary" onClick={() => save(url, name)}>Salvar no celular</button>
      {canShare && <button className="button" onClick={() => share(url, name)}>Compartilhar</button>}
    </>
  );
}

/** A pasta fica no computador: no celular, o botão diz onde ela vai abrir. */
export function FolderButton({ onOpen, disabled, what = "Abrir pasta" }: { onOpen: () => void; disabled?: boolean; what?: string }) {
  return <button className="button" disabled={disabled} onClick={onOpen}>{isPhone ? `${what} no computador` : what}</button>;
}

/** Nome de arquivo com o título do vídeo. */
export const fileName = (title: string, ending: string) => `${title.replace(/[\\/:*?"<>|]+/g, " ").trim().slice(0, 80) || "Vortex"}${ending}`;
