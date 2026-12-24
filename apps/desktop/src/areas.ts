// As áreas do canal, na ordem do fluxo de produção.

export interface Area {
  id: string;
  label: string;
}

export const AREA_GROUPS: { label: string; areas: Area[] }[] = [
  {
    label: "Canal",
    areas: [
      { id: "create", label: "Criar" },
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
      { id: "assets", label: "Assets" },
      { id: "history", label: "Histórico" },
    ],
  },
];

export const AREAS = AREA_GROUPS.flatMap((g) => g.areas);
