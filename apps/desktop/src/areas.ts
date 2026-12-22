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
      { id: "references", label: "Referências" },
      { id: "analysis", label: "Engenharia reversa" },
      { id: "blueprint", label: "Molde do canal" },
      { id: "skills", label: "Biblioteca de Skills" },
    ],
  },
  {
    label: "Planejar",
    areas: [
      { id: "research", label: "Pesquisa editorial" },
      { id: "topics", label: "Banco de pautas" },
      { id: "scripts", label: "Roteiros" },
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
