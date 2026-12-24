//! Skills globais que vêm com o aplicativo, de `skills/global`.

use crate::{Package, Result, SkillError};

const SOURCES: &[(&str, &str)] = &[
    (
        include_str!("../../skills/global/channel-research/skill.json"),
        include_str!("../../skills/global/channel-research/SKILL.md"),
    ),
    (
        include_str!("../../skills/global/scriptwriting/skill.json"),
        include_str!("../../skills/global/scriptwriting/SKILL.md"),
    ),
    (
        include_str!("../../skills/global/video-blueprint/skill.json"),
        include_str!("../../skills/global/video-blueprint/SKILL.md"),
    ),
    (
        include_str!("../../skills/global/video-production/skill.json"),
        include_str!("../../skills/global/video-production/SKILL.md"),
    ),
    (
        include_str!("../../skills/global/code-scenes/skill.json"),
        include_str!("../../skills/global/code-scenes/SKILL.md"),
    ),
    (
        include_str!("../../skills/global/generated-media/skill.json"),
        include_str!("../../skills/global/generated-media/SKILL.md"),
    ),
    (
        include_str!("../../skills/global/content-packaging/skill.json"),
        include_str!("../../skills/global/content-packaging/SKILL.md"),
    ),
];

pub(crate) fn packages() -> Result<Vec<Package>> {
    SOURCES
        .iter()
        .map(|(manifest, instructions)| {
            Ok(Package {
                manifest: serde_json::from_str(manifest)
                    .map_err(|e| SkillError::Invalid(format!("Skill interna inválida: {e}")))?,
                instructions: (*instructions).into(),
                files: Default::default(),
            }
            .normalized())
        })
        .collect()
}
