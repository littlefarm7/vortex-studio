import type { ChannelIdentity } from "../api";

const PLATFORMS = ["YouTube", "YouTube Shorts", "TikTok", "Instagram", "Facebook", "Kwai"];

export const EMPTY_IDENTITY: ChannelIdentity = {
  name: "",
  description: "",
  niche: "",
  audience: "",
  platforms: [],
  guidelines: "",
  visual_style: "",
  language: "Português (Brasil)",
};

type TextKey = Exclude<keyof ChannelIdentity, "platforms">;

export function IdentityFields({ value, onChange }: {
  value: ChannelIdentity;
  onChange: (next: ChannelIdentity) => void;
}) {
  const bind = (key: TextKey) => ({
    value: value[key],
    onChange: (e: { target: { value: string } }) => onChange({ ...value, [key]: e.target.value }),
  });
  // Mantém plataformas salvas que não estão na lista padrão.
  const options = [...new Set([...PLATFORMS, ...value.platforms])];

  return (
    <>
      <label className="field">
        Nome
        <input {...bind("name")} maxLength={80} required />
      </label>
      <label className="field">
        Descrição
        <textarea {...bind("description")} rows={2} />
      </label>
      <div className="field-row">
        <label className="field">
          Nicho
          <input {...bind("niche")} placeholder="Geopolítica e documentários" />
        </label>
        <label className="field">
          Público-alvo
          <input {...bind("audience")} placeholder="Jovens e adultos" />
        </label>
      </div>
      <fieldset className="field">
        <legend>Plataformas</legend>
        <div className="checks">
          {options.map((p) => (
            <label key={p} className="check">
              <input
                type="checkbox"
                checked={value.platforms.includes(p)}
                onChange={(e) =>
                  onChange({
                    ...value,
                    platforms: e.target.checked
                      ? [...value.platforms, p]
                      : value.platforms.filter((x) => x !== p),
                  })
                }
              />
              {p}
            </label>
          ))}
        </div>
      </fieldset>
      <label className="field">
        Idioma
        <input {...bind("language")} />
      </label>
      <label className="field">
        Estilo audiovisual
        <textarea {...bind("visual_style")} rows={2} placeholder="Documentário cinematográfico com mapas animados" />
      </label>
      <label className="field">
        Diretrizes editoriais
        <textarea {...bind("guidelines")} rows={4} placeholder="Tom de voz, temas a evitar, regras de checagem de fatos" />
      </label>
    </>
  );
}
