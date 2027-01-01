//! Registro de Skills: liga o banco às pastas das versões.

use crate::{
    invalid,
    package::{hash, Package},
    validate::{self, Check, Level},
    Result, SkillError,
};
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
    time::{SystemTime, UNIX_EPOCH},
};
use vortex_storage::{Author, Skill, SkillEvent, SkillVersion, StorageError, Store, VersionStatus};

pub struct Skills {
    store: Mutex<Store>,
    global_root: PathBuf,
}

/// Resultado de criar ou atualizar.
#[derive(Debug, Clone, Serialize)]
pub struct Saved {
    pub skill_id: String,
    pub version: u32,
    pub status: VersionStatus,
    pub report: Vec<Check>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SkillDetail {
    pub skill: Skill,
    pub versions: Vec<SkillVersion>,
    pub events: Vec<SkillEvent>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FileInfo {
    pub path: String,
    pub size: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct VersionView {
    pub manifest: crate::Manifest,
    pub instructions: String,
    pub files: Vec<FileInfo>,
    /// Os arquivos são os mesmos que foram validados.
    pub intact: bool,
}

/// Skill pronta para o agente usar em um canal.
#[derive(Debug, Clone, Serialize)]
pub struct AvailableSkill {
    pub slug: String,
    pub name: String,
    pub description: String,
    pub global: bool,
}

pub struct LoadedSkill {
    pub version: u32,
    pub dir: PathBuf,
    pub package: Package,
}

impl Skills {
    /// `global_root` guarda as Skills globais. As de canal ficam na pasta dele.
    pub fn new(store: Store, global_root: PathBuf) -> Self {
        Self {
            store: Mutex::new(store),
            global_root,
        }
    }

    pub fn list(&self, channel_id: Option<&str>) -> Result<Vec<Skill>> {
        Ok(self.store().list_skills(channel_id)?)
    }

    pub fn detail(&self, id: &str) -> Result<SkillDetail> {
        let store = self.store();
        Ok(SkillDetail {
            skill: store.get_skill(id)?,
            versions: store.list_skill_versions(id)?,
            events: store.list_skill_events(id)?,
        })
    }

    pub fn view(&self, id: &str, version: u32) -> Result<VersionView> {
        let (_, record, dir) = self.locate(id, version)?;
        let package = Package::read(&dir)?;
        Ok(VersionView {
            files: package
                .files
                .iter()
                .map(|(path, content)| FileInfo {
                    path: path.clone(),
                    size: content.len(),
                })
                .collect(),
            manifest: package.manifest,
            instructions: package.instructions,
            intact: hash(&dir)? == record.hash,
        })
    }

    /// Conteúdo de um arquivo de texto. Só arquivos que fazem parte da versão.
    pub fn read_file(&self, id: &str, version: u32, path: &str) -> Result<String> {
        let (_, _, dir) = self.locate(id, version)?;
        text_file(&Package::read(&dir)?, path)
    }

    pub fn package(&self, id: &str, version: u32) -> Result<Package> {
        let (_, _, dir) = self.locate(id, version)?;
        Package::read(&dir)
    }

    pub fn skill_dir(&self, id: &str) -> Result<PathBuf> {
        let skill = self.store().get_skill(id)?;
        self.dir_of(&skill)
    }

    /// Cria uma Skill nova. A primeira versão só entra em uso se for válida.
    /// `run_test` autoriza executar o teste próprio dela.
    pub async fn create(
        &self,
        channel_id: Option<&str>,
        package: Package,
        author: Author,
        notes: &str,
        run_test: bool,
    ) -> Result<Saved> {
        let package = package.normalized();
        reject_bad_content(&package, author)?;
        let skill = Skill {
            id: uuid::Uuid::new_v4().to_string(),
            channel_id: channel_id.map(Into::into),
            slug: package.manifest.id.clone(),
            name: package.manifest.name.clone(),
            description: package.manifest.description.clone(),
            active_version: None,
            enabled: true,
            created_at: now(),
        };
        if let Some(channel) = channel_id {
            self.store().require_available(channel)?;
        }
        self.store().insert_skill(&skill)?;
        let saved = self
            .save_version(&skill, package, author, notes, run_test)
            .await;
        if saved.is_err() {
            let _ = self.store().remove_skill_without_versions(&skill.id);
        }
        saved
    }

    /// Cria outra versão. A que está em uso continua valendo até a nova passar.
    pub async fn update(
        &self,
        id: &str,
        mut package: Package,
        author: Author,
        notes: &str,
        run_test: bool,
    ) -> Result<Saved> {
        let skill = self.store().get_skill(id)?;
        package.manifest.id = skill.slug.clone();
        let mut package = package.normalized();
        package.manifest.id = skill.slug.clone();
        reject_bad_content(&package, author)?;
        let versions = self.store().list_skill_versions(id)?;
        if let Some(latest) = versions.first() {
            let mut current = self.package(id, latest.number).unwrap_or_default();
            current.manifest.version = 0;
            if current == package {
                return invalid("Nada mudou em relação à última versão.");
            }
        }
        self.save_version(&skill, package, author, notes, run_test)
            .await
    }

    async fn save_version(
        &self,
        skill: &Skill,
        mut package: Package,
        author: Author,
        notes: &str,
        run_test: bool,
    ) -> Result<Saved> {
        if let Some(channel) = &skill.channel_id {
            self.store().require_available(channel)?;
        }
        let base = self.dir_of(skill)?;
        fs::create_dir_all(&base)?;
        let last = self
            .store()
            .list_skill_versions(&skill.id)?
            .first()
            .map_or(0, |v| v.number);
        // Pula números cuja pasta já exista, para nunca gravar por cima.
        let number = (last + 1..)
            .find(|n| !version_dir(&base, *n).exists())
            .unwrap_or(last + 1);
        package.manifest.version = number;

        // Grava ao lado e renomeia: uma falha no meio não deixa versão pela metade.
        let staging = base.join(format!(".staging-{}", uuid::Uuid::new_v4()));
        let dir = version_dir(&base, number);
        let written = package.write(&staging).and_then(|()| {
            fs::rename(&staging, &dir)?;
            hash(&dir)
        });
        let hash = match written {
            Ok(hash) => hash,
            Err(e) => {
                let _ = fs::remove_dir_all(&staging);
                return Err(e);
            }
        };
        {
            let store = self.store();
            store.insert_skill_version(
                &skill.id,
                &SkillVersion {
                    number,
                    author,
                    notes: notes.trim().into(),
                    status: VersionStatus::Pending,
                    hash,
                    report: serde_json::Value::Array(vec![]),
                    created_at: now(),
                },
            )?;
            store.record_skill_event(skill, &format!("versão {number} criada"))?;
        }
        self.validate(&skill.id, number, run_test).await
    }

    /// Verifica uma versão. Se passar, ela entra em uso.
    pub async fn validate(&self, id: &str, version: u32, run_test: bool) -> Result<Saved> {
        let (skill, record, dir) = self.locate(id, version)?;
        if hash(&dir)? != record.hash {
            return Err(SkillError::Tampered(skill.name, version));
        }
        let package = Package::read(&dir)?;
        let report =
            validate::full(&package, &dir, record.author == Author::Agent, run_test).await?;
        let status = validate::status(&report);
        let json = serde_json::to_value(&report).map_err(StorageError::from)?;
        let store = self.store();
        store.set_skill_report(id, version, status, &json)?;
        match status {
            VersionStatus::Valid => activate(&store, &skill, version, &package, "em uso")?,
            VersionStatus::Invalid => {
                store.record_skill_event(&skill, &format!("versão {version} reprovada"))?
            }
            VersionStatus::Pending => {}
        }
        Ok(Saved {
            skill_id: id.into(),
            version,
            status,
            report,
        })
    }

    /// Volta a usar uma versão já validada.
    pub fn restore(&self, id: &str, version: u32) -> Result<()> {
        let (skill, record, dir) = self.locate(id, version)?;
        if hash(&dir)? != record.hash {
            return Err(SkillError::Tampered(skill.name, version));
        }
        let package = Package::read(&dir)?;
        activate(&self.store(), &skill, version, &package, "restaurada")
    }

    pub fn set_enabled(&self, id: &str, enabled: bool) -> Result<()> {
        let store = self.store();
        let skill = store.get_skill(id)?;
        if skill.enabled != enabled {
            store.set_skill_enabled(id, enabled)?;
            store.record_skill_event(&skill, if enabled { "ativada" } else { "desativada" })?;
        }
        Ok(())
    }

    /// Copia a versão em uso para outro nível. O destino é validado de novo e
    /// segue independente do original.
    pub async fn copy(&self, id: &str, channel_id: Option<&str>, run_test: bool) -> Result<Saved> {
        let skill = self.store().get_skill(id)?;
        if skill.channel_id.as_deref() == channel_id {
            return invalid("A Skill já está neste nível.");
        }
        let Some(version) = skill.active_version else {
            return invalid("Só é possível copiar uma Skill com versão em uso.");
        };
        let record = self.store().get_skill_version(id, version)?;
        if !self.view(id, version)?.intact {
            return Err(SkillError::Tampered(skill.name, version));
        }
        let notes = format!("Cópia de {}, versão {version}", skill.name);
        let package = self.package(id, version)?;
        self.create(channel_id, package, record.author, &notes, run_test)
            .await
    }

    /// Skills que o agente pode usar no canal. A do canal substitui a global
    /// de mesmo identificador, mesmo que esteja desativada.
    pub fn available(&self, channel_id: &str) -> Result<Vec<AvailableSkill>> {
        let store = self.store();
        let own = store.list_skills(Some(channel_id))?;
        let global = store
            .list_skills(None)?
            .into_iter()
            .filter(|g| !own.iter().any(|o| o.slug == g.slug))
            .collect::<Vec<_>>();
        Ok(own
            .into_iter()
            .chain(global)
            .filter(|s| s.enabled && s.active_version.is_some())
            .map(|s| AvailableSkill {
                global: s.channel_id.is_none(),
                slug: s.slug,
                name: s.name,
                description: s.description,
            })
            .collect())
    }

    /// Carrega a versão em uso, depois de conferir a integridade.
    pub fn load(&self, channel_id: &str, slug: &str) -> Result<LoadedSkill> {
        let not_found = || {
            SkillError::Invalid(format!(
                "A Skill \"{slug}\" não está disponível neste canal."
            ))
        };
        let available = self.available(channel_id)?;
        let found = available
            .iter()
            .find(|s| s.slug == slug)
            .ok_or_else(not_found)?;
        let scope = (!found.global).then_some(channel_id);
        let skill = self
            .store()
            .find_skill(scope, slug)?
            .ok_or_else(not_found)?;
        let version = skill.active_version.ok_or_else(not_found)?;
        let (_, record, dir) = self.locate(&skill.id, version)?;
        if hash(&dir)? != record.hash {
            return Err(SkillError::Tampered(skill.name, version));
        }
        Ok(LoadedSkill {
            version,
            package: Package::read(&dir)?,
            dir,
        })
    }

    /// Instala ou atualiza as Skills que vêm com o aplicativo. Se o usuário tiver
    /// a própria versão em uso, ela é mantida e nada muda.
    pub async fn install_builtin(&self) -> Result<()> {
        for package in crate::builtin::packages()? {
            let slug = package.manifest.id.clone();
            let Some(skill) = self.find(None, &slug)? else {
                self.create(None, package, Author::App, "Incluída no aplicativo", false)
                    .await?;
                continue;
            };
            let versions = self.store().list_skill_versions(&skill.id)?;
            let customized = versions
                .iter()
                .any(|v| Some(v.number) == skill.active_version && v.author != Author::App);
            let Some(latest) = versions.iter().find(|v| v.author == Author::App) else {
                continue; // O usuário já tinha uma Skill com este identificador.
            };
            let mut installed = self.package(&skill.id, latest.number).unwrap_or_default();
            installed.manifest.version = 0;
            if customized || installed == package {
                continue;
            }
            self.update(
                &skill.id,
                package,
                Author::App,
                "Atualizada com o aplicativo",
                false,
            )
            .await?;
        }
        Ok(())
    }

    /// Reinstala uma Skill distribuída com o aplicativo, criando uma versão nova
    /// a partir dos arquivos originais, mesmo que a Skill tenha sido editada.
    pub async fn reinstall_builtin(&self, slug: &str) -> Result<Saved> {
        let package = crate::builtin::packages()?
            .into_iter()
            .find(|p| p.manifest.id == slug)
            .ok_or_else(|| {
                SkillError::Invalid(format!("A Skill \"{slug}\" não vem com o aplicativo."))
            })?;
        match self.find(None, slug)? {
            Some(skill) => {
                self.update(
                    &skill.id,
                    package,
                    Author::App,
                    "Restaurada dos arquivos originais",
                    false,
                )
                .await
            }
            None => {
                self.create(
                    None,
                    package,
                    Author::App,
                    "Restaurada dos arquivos originais",
                    false,
                )
                .await
            }
        }
    }

    pub fn find(&self, channel_id: Option<&str>, slug: &str) -> Result<Option<Skill>> {
        Ok(self.store().find_skill(channel_id, slug)?)
    }

    fn locate(&self, id: &str, version: u32) -> Result<(Skill, SkillVersion, PathBuf)> {
        let (skill, record) = {
            let store = self.store();
            (store.get_skill(id)?, store.get_skill_version(id, version)?)
        };
        let dir = version_dir(&self.dir_of(&skill)?, version);
        if !dir.is_dir() {
            return invalid(format!(
                "A pasta da versão {version} da Skill \"{}\" não foi encontrada.",
                skill.name
            ));
        }
        Ok((skill, record, dir))
    }

    fn dir_of(&self, skill: &Skill) -> Result<PathBuf> {
        let root = match &skill.channel_id {
            Some(channel) => self.store().channel_dir(channel)?.join("Skills"),
            None => self.global_root.clone(),
        };
        Ok(root.join(&skill.slug))
    }

    fn store(&self) -> MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl LoadedSkill {
    pub fn read_file(&self, path: &str) -> Result<String> {
        text_file(&self.package, path)
    }
}

/// Erros de conteúdo são devolvidos na hora, sem criar uma versão inútil.
fn reject_bad_content(package: &Package, author: Author) -> Result<()> {
    let problems: Vec<String> = validate::content(package, author == Author::Agent)
        .into_iter()
        .filter(|c| c.level == Level::Error)
        .map(|c| c.message)
        .collect();
    if problems.is_empty() {
        Ok(())
    } else {
        invalid(problems.join("\n"))
    }
}

fn activate(
    store: &Store,
    skill: &Skill,
    version: u32,
    package: &Package,
    verb: &str,
) -> Result<()> {
    let m = &package.manifest;
    store.activate_skill_version(&skill.id, version, &m.name, &m.description)?;
    store.record_skill_event(skill, &format!("versão {version} {verb}"))?;
    Ok(())
}

fn text_file(package: &Package, path: &str) -> Result<String> {
    let Some(bytes) = package.files.get(path) else {
        return invalid(format!("A Skill não tem o arquivo \"{path}\"."));
    };
    String::from_utf8(bytes.clone())
        .map_err(|_| SkillError::Invalid(format!("\"{path}\" não é um arquivo de texto.")))
}

fn version_dir(base: &Path, number: u32) -> PathBuf {
    base.join(format!("v{number}"))
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}
