// O pedido de vídeo: o que o usuário escolheu na tela Criar vira um texto para o assistente.
import type { Format } from "./api";

export type Visual = "code" | "generated" | "mixed";

export interface Options {
  style: string;
  format: Format;
  seconds: number;
  captions: boolean;
  visual: Visual;
}

export const STYLES: { id: string; name: string; about: string }[] = [
  { id: "livre", name: "Estilo livre", about: "" },
  { id: "curiosidades", name: "Curiosidades rápidas", about: "Curiosidade rápida: abra com o fato mais estranho, revele um detalhe por cena, frases curtas, cortes a cada 2 a 4 segundos e fim que surpreende." },
  { id: "documentario", name: "Documentário", about: "Documentário: tom sóbrio, contexto antes da revelação, mapas e datas, ritmo que respira e fim que faz pensar." },
  { id: "explicacao", name: "Explicação passo a passo", about: "Explicação: uma pergunta clara, um conceito por cena, exemplo concreto, diagramas e dados, e resumo no fim." },
  { id: "misterio", name: "História e mistério", about: "História de mistério: comece pela pergunta sem resposta, entregue pistas aos poucos, clima escuro e virada perto do fim. Separe fato de lenda." },
  { id: "lista", name: "Lista", about: "Lista numerada: cada item com título, número na tela e um motivo; o mais forte por último." },
];

export const VISUALS: Record<Visual, { name: string; about: string }> = {
  code: { name: "Código", about: "Mapas, dados, textos e 3D desenhados pelo Vortex. Sem custo por vídeo." },
  generated: { name: "IA generativa", about: "Cenas filmadas pelo Muse Video. Usa a sua cota ou o seu saldo." },
  mixed: { name: "Os dois", about: "Filmagens do Muse com textos, mapas e dados em código por cima." },
};

const VISUAL_TEXT: Record<Visual, string> = {
  code: "Visual: só camadas e cenas em código.",
  generated: "Visual: cenas filmadas com o Muse Video, seguindo a Skill generated-media. Títulos, dados e legendas ficam nas camadas.",
  mixed: "Visual misto: gere com o Muse, pela Skill generated-media, só as cenas que pedem filmagem. O resto é feito em código.",
};

/** Separa o que o usuário escreveu do que o aplicativo acrescentou. */
const MARK = "\n\n[Pedido do Vortex]\n";

export function split(text: string): { text: string; chips: string[] } {
  const at = text.indexOf(MARK);
  if (at < 0) return { text, chips: [] };
  const first = text.slice(at + MARK.length).split("\n")[0];
  return { text: text.slice(0, at), chips: first.split(" | ") };
}

function details(o: Options, mold: string | null): string {
  const style = STYLES.find((s) => s.id === o.style);
  const chips = [mold ?? style?.name ?? "Estilo livre", o.format, `${o.seconds} s`, VISUALS[o.visual].name, o.captions ? "Com legenda" : "Sem legenda"];
  return [
    chips.join(" | "),
    `Formato ${o.format}, cerca de ${o.seconds} segundos. ${o.captions ? "Com legendas." : "Sem legendas: grave captions como false no plano."}`,
    VISUAL_TEXT[o.visual],
    mold ? `Siga o estilo do Blueprint "${mold}": carregue a Skill "Produção: ${mold}".` : style?.about ?? "",
    mold ? "" : "Se o canal tiver um molde, siga a Skill de produção dele.",
  ].filter(Boolean).join("\n");
}

const FINISH = "Vá até o fim sem parar para perguntar. No fim, diga em poucas linhas o que foi feito e o que conferir.";

export const fullVideo = (theme: string, o: Options, mold: string | null) =>
  `${theme}${MARK}${details(o, mold)}
Faça um vídeo completo sobre este tema. Use as Skills scriptwriting, video-production e content-packaging, nesta ordem: pesquise e leia as fontes, grave o roteiro, crie o vídeo com create_video_from_script, planeje e confira todas as cenas, renderize e grave o pacote de publicação.
${FINISH}`;

export const fromScript = (script: string, o: Options, mold: string | null) =>
  `${script}${MARK}${details(o, mold)}
O texto acima é o roteiro pronto. Grave-o com save_script, dividido em cenas, sem mudar as palavras da narração. Depois, crie o vídeo com create_video_from_script, planeje e confira as cenas com a Skill video-production, renderize e grave o pacote com a Skill content-packaging. A duração é a da leitura do texto.
Se algo no texto parecer errado, não altere: avise no fim.
${FINISH}`;

/** Um molde só, com todas as referências do canal. */
export const studyAll = () =>
  `Una todas as referências do canal em um molde${MARK}Molde completo
Siga a Skill video-blueprint: chame study_references sem ids, para pegar todas, e grave um Blueprint com o que se repete entre elas e as melhores técnicas de cada uma. Se o canal já tiver molde, melhore esse mesmo. Ele já vira uma Skill do canal.
Diga quantas referências entraram e se alguma ficou de fora.
Diga o que identifica o estilo, o que o Vortex refaz e o que não refaz.`;
