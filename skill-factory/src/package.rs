//! O conteúdo de uma versão: leitura, gravação e impressão digital.

use crate::{invalid, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    path::{Component, Path},
};
use vortex_storage::folder_name;

pub(crate) const MANIFEST: &str = "skill.json";
pub(crate) const INSTRUCTIONS: &str = "SKILL.md";
const MAX_FILES: usize = 200;
const MAX_BYTES: u64 = 20 * 1024 * 1024;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Dependencies {
    /// Programas que precisam estar no PATH, como `ffmpeg`.
    #[serde(default)]
    pub programs: Vec<String>,
    /// Pacotes Python, como `numpy>=2`.
    #[serde(default)]
    pub python: Vec<String>,
    /// Pacotes npm. Declarados, mas não verificados.
    #[serde(default)]
    pub npm: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub description: String,
    /// Preenchida pelo registro ao gravar.
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub dependencies: Dependencies,
    /// Script que confere se a Skill funciona. Código 0 significa aprovado.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test: Option<String>,
    /// O que verificar no resultado antes de considerá-lo pronto.
    #[serde(default)]
    pub quality: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Package {
    pub manifest: Manifest,
    pub instructions: String,
    /// Demais arquivos, por caminho relativo com `/`.
    pub files: BTreeMap<String, Vec<u8>>,
}

impl Package {
    /// Lê uma versão gravada pelo aplicativo.
    pub(crate) fn read(dir: &Path) -> Result<Self> {
        let mut files = read_files(dir)?;
        let manifest = files
            .remove(MANIFEST)
            .ok_or_else(|| crate::SkillError::Invalid(format!("Falta o arquivo {MANIFEST}.")))?;
        let instructions = files.remove(INSTRUCTIONS).unwrap_or_default();
        Ok(Self {
            manifest: parse_manifest(&manifest)?,
            instructions: text(INSTRUCTIONS, instructions)?,
            files,
        })
    }

    /// Lê uma pasta externa. Aceita Skills do Vortex e o formato aberto de
    /// Agent Skills, em que nome e descrição ficam no cabeçalho do `SKILL.md`.
    pub fn import(dir: &Path) -> Result<Self> {
        let mut files = read_files(dir)?;
        let Some(instructions) = files.remove(INSTRUCTIONS) else {
            return invalid(format!(
                "A pasta escolhida não tem o arquivo {INSTRUCTIONS}."
            ));
        };
        let (header, body) = split_header(&text(INSTRUCTIONS, instructions)?);
        let mut manifest = match files.remove(MANIFEST) {
            Some(bytes) => parse_manifest(&bytes)?,
            None => Manifest::default(),
        };
        for (field, key) in [
            (&mut manifest.name, "name"),
            (&mut manifest.description, "description"),
        ] {
            if field.trim().is_empty() {
                *field = header.get(key).cloned().unwrap_or_default();
            }
        }
        Ok(Self {
            manifest,
            instructions: body,
            files,
        }
        .normalized())
    }

    /// Remove espaços e itens vazios e define o identificador, se faltar.
    pub(crate) fn normalized(mut self) -> Self {
        let m = &mut self.manifest;
        let clean = |items: &mut Vec<String>| {
            *items = items
                .iter()
                .map(|i| i.trim().to_string())
                .filter(|i| !i.is_empty())
                .collect();
        };
        m.name = m.name.trim().into();
        m.description = m.description.trim().into();
        m.version = 0;
        clean(&mut m.quality);
        clean(&mut m.dependencies.programs);
        clean(&mut m.dependencies.python);
        clean(&mut m.dependencies.npm);
        m.test = m
            .test
            .take()
            .map(|t| t.trim().replace('\\', "/"))
            .filter(|t| !t.is_empty());
        let source = if m.id.trim().is_empty() {
            &m.name
        } else {
            &m.id
        };
        m.id = folder_name(source).to_lowercase();
        self.instructions = self.instructions.trim().into();
        self
    }

    pub(crate) fn write(&self, dir: &Path) -> Result<()> {
        fs::create_dir_all(dir)?;
        let manifest = serde_json::to_vec_pretty(&self.manifest)
            .map_err(vortex_storage::StorageError::from)?;
        fs::write(dir.join(MANIFEST), manifest)?;
        fs::write(dir.join(INSTRUCTIONS), &self.instructions)?;
        for (path, content) in &self.files {
            let target = dir.join(path);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(target, content)?;
        }
        Ok(())
    }

    /// Scripts que o agente pode executar: os de `scripts/` com interpretador conhecido.
    pub fn scripts(&self) -> Vec<&str> {
        self.files
            .keys()
            .map(String::as_str)
            .filter(|p| p.starts_with("scripts/") && crate::interpreter(p).is_some())
            .collect()
    }
}

/// Impressão digital de tudo o que está na pasta, inclusive arquivos a mais.
pub(crate) fn hash(dir: &Path) -> Result<String> {
    let mut hasher = Sha256::new();
    for (path, content) in read_files(dir)? {
        // Os tamanhos impedem que conteúdos diferentes gerem a mesma sequência.
        hasher.update((path.len() as u64).to_le_bytes());
        hasher.update(path.as_bytes());
        hasher.update((content.len() as u64).to_le_bytes());
        hasher.update(&content);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// Aceita só caminhos relativos simples.
pub(crate) fn is_safe_path(path: &str) -> bool {
    !path.is_empty()
        && !path.contains(['\\', ':'])
        && !path.ends_with('/')
        && Path::new(path)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
}

fn read_files(root: &Path) -> Result<BTreeMap<String, Vec<u8>>> {
    let mut files = BTreeMap::new();
    let mut total = 0;
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            // Restos de ferramentas, que não fazem parte da Skill.
            if name.starts_with('.') || matches!(name.as_str(), "node_modules" | "__pycache__") {
                continue;
            }
            let path = entry.path();
            let kind = entry.file_type()?;
            if kind.is_symlink() {
                return invalid(format!("\"{name}\" é um atalho. Copie o arquivo real."));
            }
            if kind.is_dir() {
                pending.push(path);
                continue;
            }
            total += entry.metadata()?.len();
            if total > MAX_BYTES || files.len() >= MAX_FILES {
                return invalid(format!(
                    "A Skill pode ter até {MAX_FILES} arquivos e {} MB.",
                    MAX_BYTES / 1024 / 1024
                ));
            }
            let relative = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            files.insert(relative, fs::read(&path)?);
        }
    }
    Ok(files)
}

fn parse_manifest(bytes: &[u8]) -> Result<Manifest> {
    serde_json::from_slice(bytes)
        .map_err(|e| crate::SkillError::Invalid(format!("{MANIFEST} inválido: {e}")))
}

fn text(name: &str, bytes: Vec<u8>) -> Result<String> {
    String::from_utf8(bytes)
        .map_err(|_| crate::SkillError::Invalid(format!("{name} não é um arquivo de texto.")))
}

/// Separa o cabeçalho `---` do corpo. Entende `chave: valor` e textos em bloco
/// (`>` e `|`), que é o que o formato de Agent Skills usa em nome e descrição.
fn split_header(source: &str) -> (BTreeMap<String, String>, String) {
    let source = source.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let Some((header, body)) = source
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---"))
    else {
        return (BTreeMap::new(), source);
    };
    let mut fields = BTreeMap::<String, String>::new();
    let mut last = String::new();
    for line in header.lines() {
        if line.starts_with([' ', '\t']) {
            if let Some(value) = fields.get_mut(&last) {
                if !value.is_empty() {
                    value.push(' ');
                }
                value.push_str(line.trim());
            }
        } else if let Some((key, value)) = line.split_once(':') {
            let value = value.trim();
            let value = match value {
                ">" | "|" | ">-" | "|-" => "",
                v => v
                    .strip_prefix('"')
                    .and_then(|v| v.strip_suffix('"'))
                    .or_else(|| v.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')))
                    .unwrap_or(v),
            };
            last = key.trim().into();
            fields.insert(last.clone(), value.into());
        }
    }
    let body = body.split_once('\n').map_or("", |(_, b)| b);
    (fields, body.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_agent_skills_header() {
        let (h, body) = split_header(
            "---\r\nname: \"mapas\"\r\ndescription: >\r\n  Cria mapas\r\n  animados: rápidos\r\n---\r\n# Uso\r\ntexto",
        );
        assert_eq!(h["name"], "mapas");
        assert_eq!(h["description"], "Cria mapas animados: rápidos");
        assert_eq!(body, "# Uso\ntexto");
        assert_eq!(split_header("sem cabeçalho").1, "sem cabeçalho");
    }

    #[test]
    fn unsafe_paths_are_refused() {
        for bad in ["", "../a", "/a", "a/../b", "a\\b", "C:/a", "a/"] {
            assert!(!is_safe_path(bad), "{bad}");
        }
        assert!(is_safe_path("scripts/a.py"));
    }
}
