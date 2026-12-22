// As 12 áreas do canal, na ordem do fluxo de produção.
// `planned` marca o que ainda não existe: a interface mostra o estado real.

export interface Planned {
  phase: number;
  summary: string;
  /** Pasta do canal onde os arquivos desta área vão ficar. */
  folder?: string;
}

export interface Area {
  id: string;
  label: string;
  planned?: Planned;
}

export const AREA_GROUPS: { label: string; areas: Area[] }[] = [
  {
    label: "Canal",
    areas: [
      { id: "overview", label: "Visão geral" },
      { id: "identity", label: "Identidade do canal" },
    ],
  },
  {
    label: "Aprender",
    areas: [
      {
        id: "references",
        label: "Referências",
        planned: {
          phase: 5,
          summary: "Adicionar vídeos de referência por arquivo ou link.",
          folder: "References",
        },
      },
      {
        id: "analysis",
        label: "Engenharia reversa",
        planned: {
          phase: 5,
          summary: "Extrair quadros, cortes, ritmo e som das referências e gerar o Video Blueprint.",
          folder: "Blueprints",
        },
      },
      {
        id: "blueprint",
        label: "Molde do canal",
        planned: {
          phase: 5,
          summary: "Reunir os Blueprints em um molde de produção do canal.",
          folder: "Blueprints",
        },
      },
      {
        id: "skills",
        label: "Biblioteca de Skills",
        planned: {
          phase: 3,
          summary: "Criar, validar e versionar as Skills deste canal.",
          folder: "Skills",
        },
      },
    ],
  },
  {
    label: "Planejar",
    areas: [
      {
        id: "research",
        label: "Pesquisa editorial",
        planned: { phase: 4, summary: "Pesquisar temas com fontes, usando a identidade do canal." },
      },
      {
        id: "topics",
        label: "Banco de pautas",
        planned: { phase: 4, summary: "Guardar e priorizar as pautas do canal." },
      },
      {
        id: "scripts",
        label: "Roteiros",
        planned: {
          phase: 4,
          summary: "Escrever roteiros divididos em cenas, com fontes e direção audiovisual.",
          folder: "Scripts",
        },
      },
    ],
  },
  {
    label: "Produzir",
    areas: [
      { id: "production", label: "Produção" },
      {
        id: "assets",
        label: "Assets",
        planned: {
          phase: 6,
          summary: "Organizar imagens, áudios, fontes e gráficos usados nos vídeos.",
          folder: "Assets",
        },
      },
      { id: "history", label: "Histórico" },
    ],
  },
];

export const AREAS = AREA_GROUPS.flatMap((g) => g.areas);

export const GLOBAL_PLANNED: Record<"skills" | "models", { label: string } & Planned> = {
  skills: {
    label: "Biblioteca de Skills",
    phase: 3,
    summary: "Reunir as Skills globais, compartilhadas entre todos os canais.",
  },
  models: {
    label: "Modelos de IA",
    phase: 2,
    summary: "Conectar Ollama, llama.cpp, Claude por chave de API e OpenCode Go, e escolher o modelo do agente.",
  },
};
