//! Skills globais que vêm com o aplicativo, de `skills/global`.

use crate::{Package, Result, SkillError};

struct Builtin {
    manifest: &'static str,
    instructions: &'static str,
    files: &'static [(&'static str, &'static str)],
}

const SOURCES: &[Builtin] = &[
    Builtin {
        manifest: include_str!("../../skills/global/channel-research/skill.json"),
        instructions: include_str!("../../skills/global/channel-research/SKILL.md"),
        files: &[],
    },
    Builtin {
        manifest: include_str!("../../skills/global/scriptwriting/skill.json"),
        instructions: include_str!("../../skills/global/scriptwriting/SKILL.md"),
        files: &[],
    },
    Builtin {
        manifest: include_str!("../../skills/global/video-blueprint/skill.json"),
        instructions: include_str!("../../skills/global/video-blueprint/SKILL.md"),
        files: &[],
    },
    Builtin {
        manifest: include_str!("../../skills/global/video-production/skill.json"),
        instructions: include_str!("../../skills/global/video-production/SKILL.md"),
        files: &[],
    },
    Builtin {
        manifest: include_str!("../../skills/global/code-scenes/skill.json"),
        instructions: include_str!("../../skills/global/code-scenes/SKILL.md"),
        files: &[],
    },
    Builtin {
        manifest: include_str!("../../skills/global/generated-media/skill.json"),
        instructions: include_str!("../../skills/global/generated-media/SKILL.md"),
        files: &[],
    },
    Builtin {
        manifest: include_str!("../../skills/global/content-packaging/skill.json"),
        instructions: include_str!("../../skills/global/content-packaging/SKILL.md"),
        files: &[],
    },
    Builtin {
        manifest: include_str!("../../skills/global/rea-video/skill.json"),
        instructions: include_str!("../../skills/global/rea-video/SKILL.md"),
        files: &[
            (
                "references/taxonomia.md",
                include_str!("../../skills/global/rea-video/references/taxonomia.md"),
            ),
            (
                "references/revisao.md",
                include_str!("../../skills/global/rea-video/references/revisao.md"),
            ),
            (
                "references/materiais.md",
                include_str!("../../skills/global/rea-video/references/materiais.md"),
            ),
            (
                "references/audio.md",
                include_str!("../../skills/global/rea-video/references/audio.md"),
            ),
            (
                "references/saida.md",
                include_str!("../../skills/global/rea-video/references/saida.md"),
            ),
            (
                "references/origem.md",
                include_str!("../../skills/global/rea-video/references/origem.md"),
            ),
            (
                "LICENSE",
                include_str!("../../skills/global/rea-video/LICENSE"),
            ),
            (
                "NOTICE",
                include_str!("../../skills/global/rea-video/NOTICE"),
            ),
        ],
    },
];

pub(crate) fn packages() -> Result<Vec<Package>> {
    SOURCES
        .iter()
        .map(|source| {
            Ok(Package {
                manifest: serde_json::from_str(source.manifest)
                    .map_err(|e| SkillError::Invalid(format!("Skill interna inválida: {e}")))?,
                instructions: source.instructions.into(),
                files: source
                    .files
                    .iter()
                    .map(|(path, content)| ((*path).to_string(), content.as_bytes().to_vec()))
                    .collect(),
            }
            .normalized())
        })
        .collect()
}
