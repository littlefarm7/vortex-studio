//! Quem pode entrar: certificado do computador, código de pareamento e aparelhos.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant, SystemTime},
};

pub(super) const CODE_LIFE: Duration = Duration::from_secs(300);
/// Depois disso, o código morre: não dá para adivinhar aos poucos.
const MAX_TRIES: u8 = 5;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Device {
    pub id: String,
    pub name: String,
    /// Só o resumo é guardado. Quem copiar o banco não consegue entrar.
    #[serde(rename = "token", default)]
    hash: String,
    pub created_at: u64,
}

struct Code {
    hash: String,
    until: Instant,
    tries: u8,
}

pub struct Access {
    pub fingerprint: String,
    pub cert: PathBuf,
    pub key: PathBuf,
    code: Mutex<Option<Code>>,
    devices: Mutex<Vec<Device>>,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hash(text: &str) -> String {
    hex(&Sha256::digest(text.as_bytes()))
}

/// 256 bits do gerador do sistema.
fn secret() -> String {
    let (a, b) = (uuid::Uuid::new_v4(), uuid::Uuid::new_v4());
    let mut hasher = Sha256::new();
    hasher.update(a.as_bytes());
    hasher.update(b.as_bytes());
    hasher.update(uuid::Uuid::new_v4().as_bytes());
    hex(&hasher.finalize())
}

impl Access {
    /// Usa o certificado guardado ou cria um. Ele não muda: os celulares o conferem.
    pub fn open(dir: &Path, devices: Vec<Device>) -> Result<Self, Box<dyn std::error::Error>> {
        fs::create_dir_all(dir)?;
        let (cert, key) = (dir.join("certificado.pem"), dir.join("chave.pem"));
        if !cert.is_file() || !key.is_file() {
            let made = rcgen::generate_simple_self_signed(["vortex.local".to_string()])?;
            write_private(&key, &made.signing_key.serialize_pem())?;
            fs::write(&cert, made.cert.pem())?;
        }
        use rustls::pki_types::{pem::PemObject, CertificateDer};
        let der = CertificateDer::from_pem_file(&cert)?;
        Ok(Self {
            fingerprint: hex(&Sha256::digest(&der)),
            cert,
            key,
            code: Mutex::default(),
            devices: Mutex::new(devices),
        })
    }

    pub fn new_code(&self) -> String {
        let code = secret()[..32].to_string();
        *self.code.lock().unwrap_or_else(|e| e.into_inner()) = Some(Code {
            hash: hash(&code),
            until: Instant::now() + CODE_LIFE,
            tries: 0,
        });
        code
    }

    /// Troca o código por uma credencial própria do aparelho.
    pub fn pair(&self, code: &str, name: &str) -> Option<(Device, String)> {
        let mut slot = self.code.lock().unwrap_or_else(|e| e.into_inner());
        let current = slot.as_mut()?;
        if Instant::now() > current.until || current.tries >= MAX_TRIES {
            *slot = None;
            return None;
        }
        current.tries += 1;
        // Comparar resumos não revela, pelo tempo, quanto do código estava certo.
        if hash(code) != current.hash {
            return None;
        }
        *slot = None;
        let token = secret();
        let name: String = name.chars().filter(|c| !c.is_control()).take(60).collect();
        let device = Device {
            id: uuid::Uuid::new_v4().simple().to_string(),
            name: if name.trim().is_empty() {
                "Celular".into()
            } else {
                name.trim().into()
            },
            hash: hash(&token),
            created_at: SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as u64),
        };
        self.list().push(device.clone());
        Some((device, token))
    }

    fn list(&self) -> std::sync::MutexGuard<'_, Vec<Device>> {
        self.devices.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Aparelho dono da credencial.
    pub fn check(&self, token: &str) -> Option<String> {
        let wanted = hash(token);
        self.list()
            .iter()
            .find(|d| d.hash == wanted)
            .map(|d| d.id.clone())
    }

    /// Para gravar, com o resumo da credencial.
    pub fn stored(&self) -> Vec<Device> {
        self.list().clone()
    }

    /// Para mostrar, sem ele.
    pub fn devices(&self) -> Vec<Device> {
        let mut list = self.stored();
        list.iter_mut().for_each(|d| d.hash.clear());
        list
    }

    pub fn remove(&self, id: &str) -> Vec<Device> {
        let mut list = self.list();
        list.retain(|d| d.id != id);
        list.clone()
    }
}

fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)?.write_all(text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn access() -> (std::path::PathBuf, Access) {
        let dir = std::env::temp_dir().join(format!("vortex-{}", uuid::Uuid::new_v4()));
        let access = Access::open(&dir, vec![]).unwrap();
        (dir, access)
    }

    #[test]
    fn a_code_pairs_one_device_once() {
        let (dir, a) = access();
        assert!(a.pair("x", "Celular").is_none(), "sem código aberto");
        let code = a.new_code();
        let (device, token) = a.pair(&code, " Meu\nMoto ").unwrap();
        assert_eq!(device.name, "MeuMoto");
        assert!(a.pair(&code, "Outro").is_none(), "o código vale uma vez");
        assert_eq!(a.check(&token), Some(device.id.clone()));
        assert!(a.check("outro").is_none());
        assert!(!serde_json::to_string(&a.stored()).unwrap().contains(&token));
        assert!(a.devices()[0].hash.is_empty());
        // O certificado e os aparelhos continuam valendo depois de reiniciar.
        let again = Access::open(&dir, a.stored()).unwrap();
        assert_eq!(again.fingerprint, a.fingerprint);
        assert!(again.check(&token).is_some());
        assert!(again.remove(&device.id).is_empty());
        assert!(again.check(&token).is_none());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn guessing_kills_the_code() {
        let (dir, a) = access();
        let code = a.new_code();
        for _ in 0..MAX_TRIES {
            assert!(a.pair("errado", "x").is_none());
        }
        assert!(a.pair(&code, "x").is_none());
        fs::remove_dir_all(dir).unwrap();
    }
}
