//! Segurança: tokens, hashes, cofre de credenciais do sistema operacional,
//! identidade TLS do serviço local e verificação de integridade de arquivos.

use base64::Engine;
use rand::RngCore;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum SecError {
    #[error("cofre de credenciais: {0}")]
    Keyring(String),
    #[error("certificado: {0}")]
    Cert(String),
    #[error("E/S: {0}")]
    Io(#[from] std::io::Error),
}
pub type SecResult<T> = Result<T, SecError>;

const SERVICE: &str = "CryptoMinerHub";

/// Token aleatório criptograficamente seguro, codificado em base64url (sem padding).
pub fn random_token(bytes: usize) -> String {
    let mut b = vec![0u8; bytes];
    rand::rngs::OsRng.fill_bytes(&mut b);
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b)
}

/// Código numérico curto (para exibir junto do QR Code).
pub fn numeric_code(digits: u32) -> String {
    let mut out = String::new();
    for _ in 0..digits {
        out.push(char::from(b'0' + (rand::rngs::OsRng.next_u32() % 10) as u8));
    }
    out
}

/// Hash SHA-256 (hex) usado para guardar tokens: o token em si nunca é gravado.
pub fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

/// Comparação em tempo constante.
pub fn ct_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

pub fn sha256_bytes(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}

pub fn sha256_file(path: &Path) -> SecResult<String> {
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex::encode(h.finalize()))
}

/// Cofre do sistema: Windows Credential Manager, Secret Service (Linux) ou Keychain (macOS).
pub mod secrets {
    use super::*;

    fn entry(name: &str) -> SecResult<keyring::Entry> {
        keyring::Entry::new(SERVICE, name).map_err(|e| SecError::Keyring(e.to_string()))
    }

    pub fn set(name: &str, value: &str) -> SecResult<()> {
        entry(name)?.set_password(value).map_err(|e| SecError::Keyring(e.to_string()))
    }

    pub fn get(name: &str) -> SecResult<Option<String>> {
        match entry(name)?.get_password() {
            Ok(v) => Ok(Some(v)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(SecError::Keyring(e.to_string())),
        }
    }

    pub fn delete(name: &str) -> SecResult<()> {
        match entry(name)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(SecError::Keyring(e.to_string())),
        }
    }
}

/// Identidade TLS autoassinada do serviço local de comunicação com o celular.
/// O celular confia no certificado pela impressão digital SHA-256 recebida no QR Code
/// (certificate pinning), então não é preciso autoridade certificadora.
#[derive(Clone)]
pub struct TlsIdentity {
    pub cert_pem: String,
    pub key_pem: String,
    pub cert_der: Vec<u8>,
    /// SHA-256 do certificado DER, hex minúsculo.
    pub fingerprint: String,
    /// Onde a chave privada está guardada (para transparência).
    pub key_storage: String,
}

pub fn tls_identity(dir: &Path) -> SecResult<TlsIdentity> {
    std::fs::create_dir_all(dir)?;
    let cert_path = dir.join("remote-cert.pem");
    let key_file = dir.join("remote-key.pem");
    let key_name_owned = tls_key_name(dir);
    let key_name = key_name_owned.as_str();

    // Tenta reaproveitar a identidade existente.
    if cert_path.exists() {
        let cert_pem = std::fs::read_to_string(&cert_path)?;
        let (key_pem, storage) = match secrets::get(key_name) {
            Ok(Some(k)) => (Some(k), "cofre do sistema"),
            _ => (std::fs::read_to_string(&key_file).ok(), "arquivo local protegido"),
        };
        if let (Some(key_pem), Some(der)) = (key_pem, pem_to_der(&cert_pem)) {
            return Ok(TlsIdentity { fingerprint: sha256_bytes(&der), cert_der: der, cert_pem, key_pem, key_storage: storage.into() });
        }
    }

    let ck = rcgen::generate_simple_self_signed(vec!["cryptominer-hub.local".to_string()]).map_err(|e| SecError::Cert(e.to_string()))?;
    let cert_pem = ck.cert.pem();
    let key_pem = ck.key_pair.serialize_pem();
    let der = ck.cert.der().to_vec();
    std::fs::write(&cert_path, &cert_pem)?;
    let storage = match secrets::set(key_name, &key_pem) {
        Ok(()) => {
            let _ = std::fs::remove_file(&key_file);
            "cofre do sistema"
        }
        Err(_) => {
            write_private(&key_file, key_pem.as_bytes())?;
            "arquivo local protegido"
        }
    };
    Ok(TlsIdentity { fingerprint: sha256_bytes(&der), cert_der: der, cert_pem, key_pem, key_storage: storage.into() })
}

/// Nome da credencial no cofre, específico da pasta de dados (instalações separadas não colidem).
pub fn tls_key_name(dir: &Path) -> String {
    format!("remote-tls-key-{}", &sha256_bytes(dir.to_string_lossy().as_bytes())[..12])
}

fn pem_to_der(pem: &str) -> Option<Vec<u8>> {
    let body: String = pem.lines().filter(|l| !l.starts_with("-----")).collect();
    base64::engine::general_purpose::STANDARD.decode(body).ok()
}

/// Grava arquivo com permissão restrita ao usuário (Unix: 0600).
pub fn write_private(path: &Path, data: &[u8]) -> SecResult<()> {
    std::fs::write(path, data)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_random_and_hashed() {
        let a = random_token(32);
        let b = random_token(32);
        assert_ne!(a, b);
        assert!(a.len() >= 42);
        assert_eq!(hash_token(&a).len(), 64);
        assert!(ct_eq(&hash_token(&a), &hash_token(&a)));
        assert!(!ct_eq(&hash_token(&a), &hash_token(&b)));
        assert_eq!(numeric_code(6).len(), 6);
    }

    #[test]
    fn file_hash_known_value() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("x");
        std::fs::write(&p, b"abc").unwrap();
        assert_eq!(sha256_file(&p).unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    #[test]
    fn tls_identity_is_stable() {
        let d = tempfile::tempdir().unwrap();
        let a = tls_identity(d.path()).unwrap();
        let b = tls_identity(d.path()).unwrap();
        assert_eq!(a.fingerprint, b.fingerprint);
        assert_eq!(a.fingerprint.len(), 64);
        assert_eq!(a.key_storage, "cofre do sistema");
        let _ = secrets::delete(&tls_key_name(d.path()));
    }

    #[test]
    fn keyring_roundtrip() {
        // Usa o cofre real do sistema operacional.
        let name = format!("test-{}", random_token(6));
        secrets::set(&name, "segredo").unwrap();
        assert_eq!(secrets::get(&name).unwrap().as_deref(), Some("segredo"));
        secrets::delete(&name).unwrap();
        assert_eq!(secrets::get(&name).unwrap(), None);
    }
}
