import { useEffect, useState } from "react";
import { api, mediaUrl, pickFiles, type Asset, type Channel } from "../api";
import { FileActions } from "./FileActions";
import { ErrorNote, Page, useAction } from "../ui";

const GROUPS: [Asset["kind"], string][] = [
  ["image", "Imagens"], ["audio", "Áudio"], ["video", "Vídeos"], ["font", "Fontes"],
];
const EXTENSIONS = [
  "png", "jpg", "jpeg", "webp", "gif", "svg", "wav", "mp3", "m4a", "ogg", "flac", "mp4", "mov", "webm", "mkv", "ttf", "otf", "woff", "woff2",
];

export function AssetsView({ channel }: { channel: Channel }) {
  const [assets, setAssets] = useState<Asset[] | null>(null);
  const { busy, error, run } = useAction();
  const load = async () => setAssets(await api.listAssets(channel.id));
  useEffect(() => void run(load), [channel]);
  return (
    <Page
      title="Assets"
      actions={
        <button
          className="button primary"
          disabled={busy || channel.folder_status !== "available"}
          onClick={() =>
            run(async () => {
              const files = await pickFiles("Materiais do canal", "Imagens, áudio e vídeo", EXTENSIONS);
              if (files.length === 0) return;
              await api.importAssets(channel.id, files);
              await load();
            })
          }
        >
          Adicionar arquivos
        </button>
      }
    >
      <p className="muted">
        Materiais usados nos vídeos deste canal. Uma imagem com o nome pedido em “Materiais necessários” de uma cena entra
        nela automaticamente. Use só o que você tem direito de usar.
      </p>
      <ErrorNote message={error} />
      {assets?.length === 0 && <p>Nenhum material.</p>}
      {GROUPS.map(([kind, label]) => {
        const group = assets?.filter((a) => a.kind === kind) ?? [];
        if (group.length === 0) return null;
        return (
          <section key={kind}>
            <h2>{label}</h2>
            <ul className="assets">
              {group.map((a) => <AssetItem key={a.path} channelId={channel.id} asset={a} onChanged={load} />)}
            </ul>
          </section>
        );
      })}
    </Page>
  );
}

function AssetItem({ channelId, asset, onChanged }: { channelId: string; asset: Asset; onChanged: () => Promise<void> }) {
  const [src, setSrc] = useState<string | null>(null);
  const { busy, error, run } = useAction();
  useEffect(() => void mediaUrl("asset", channelId, asset.path).then(setSrc, () => setSrc(null)), [channelId, asset.path]);
  const name = asset.path.split("/").at(-1);
  return (
    <li>
      {src && asset.kind === "image" && <img src={src} alt={name} loading="lazy" />}
      {src && asset.kind === "audio" && <audio src={src} controls preload="none" />}
      {src && asset.kind === "video" && <video src={src} controls preload="metadata" />}
      <span className="path">{name}</span>
      <FileActions url={src} name={name ?? "material"} />
      <button className="button danger" disabled={busy} onClick={() => {
        if (!window.confirm(`Mover “${name}” para a lixeira? Os vídeos que já usam este material não são alterados.`)) return;
        void run(async () => {
          await api.deleteFile(channelId, asset.path, "asset");
          await onChanged();
        });
      }}>Mover para a lixeira</button>
      <ErrorNote message={error} />
    </li>
  );
}
