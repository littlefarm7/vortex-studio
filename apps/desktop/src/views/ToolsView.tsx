import { useCallback, useEffect, useState } from "react";
import { api, type ToolStatus } from "../api";
import { ErrorNote, Page, useAction } from "../ui";

const TOOLS: Record<string, { name: string; use: string }> = {
  ffmpeg: { name: "FFmpeg", use: "Processar e exportar vídeo e áudio" },
  ffprobe: { name: "FFprobe", use: "Ler duração, resolução e formato dos vídeos" },
  node: { name: "Node.js", use: "Renderizar cenas com Remotion" },
  python: { name: "Python", use: "Executar scripts de análise e animação" },
  "yt-dlp": { name: "yt-dlp", use: "Obter referências por link, quando permitido" },
  whisper: { name: "Whisper", use: "Transcrever a fala das referências (pacote openai-whisper)" },
  claude: { name: "Claude Code", use: "Usar a sua assinatura do Claude no assistente" },
  ollama: { name: "Ollama", use: "Rodar modelos de IA neste computador" },
  "llama.cpp": { name: "llama.cpp", use: "Rodar modelos de IA neste computador (alternativa ao Ollama)" },
};

export function ToolsView() {
  const [tools, setTools] = useState<ToolStatus[] | null>(null);
  const { busy, error, run } = useAction();
  const check = useCallback(() => run(async () => setTools(await api.detectTools())), []);
  useEffect(() => void check(), [check]);

  return (
    <Page
      title="Ferramentas"
      actions={<button className="button" disabled={busy} onClick={check}>Verificar de novo</button>}
    >
      <p className="muted">
        Programas deste computador que as próximas fases vão usar. O Vortex Studio não instala nada sozinho.
      </p>
      <ErrorNote message={error} />
      {!tools && busy && <p className="muted">Verificando programas…</p>}
      <ul className="rows">
        {tools?.map((t) => (
          <li key={t.id}>
            <div className="row-main">
              <strong>{TOOLS[t.id]?.name ?? t.id}</strong>
              <span className="muted">{TOOLS[t.id]?.use}</span>
            </div>
            <div className="tool-state">
              <span className={t.version ? "state ok" : "state off"}>
                {t.version ? "Encontrado" : "Não encontrado"}
              </span>
              {t.version && <span className="path">{t.version}</span>}
            </div>
          </li>
        ))}
      </ul>
    </Page>
  );
}
