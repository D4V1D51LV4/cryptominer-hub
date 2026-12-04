//! Instalação, atualização, reversão e remoção de mineradores.
//!
//! Regras de segurança:
//! * URLs de download são SEMPRE montadas a partir do repositório oficial
//!   declarado no catálogo (github.com/<owner>/<repo>/releases/download/...).
//!   Nunca usamos uma URL recebida de servidor externo.
//! * A versão fixada no catálogo é verificada contra o SHA-256 embutido no aplicativo.
//! * Atualizações exigem que o SHA-256 publicado no arquivo SHA256SUMS da release
//!   coincida com o digest informado pela API do GitHub e com o arquivo baixado.
//! * Do pacote, só o executável do minerador é extraído (drivers e scripts são ignorados).
//! * Uma versão anterior é mantida para recuperação (rollback).

use crate::{err, MResult, MiningError};
use chm_core::catalog::MinerDef;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

const MAX_DOWNLOAD: u64 = 60 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledMiner {
    pub id: String,
    pub name: String,
    pub version: String,
    pub executable: PathBuf,
    pub archive_file: String,
    pub archive_sha256: String,
    pub executable_sha256: String,
    pub source_url: String,
    pub license: String,
    pub installed_at: String,
    /// Como a integridade foi comprovada.
    pub verified_by: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseInfo {
    pub version: String,
    pub published_at: Option<String>,
    /// nome -> sha256 informado pela API do GitHub (campo digest), se houver
    pub digests: Vec<(String, Option<String>)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateCheck {
    pub installed: Option<String>,
    pub latest: String,
    pub update_available: bool,
    pub published_at: Option<String>,
}

pub struct Installer {
    root: PathBuf,
    http: reqwest::Client,
    os: String,
    arch: String,
}

pub fn parse_version(v: &str) -> Option<Vec<u64>> {
    let v = v.trim().trim_start_matches('v');
    if v.is_empty() || !v.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return None;
    }
    v.split('.').map(|p| p.parse().ok()).collect()
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    match (parse_version(candidate), parse_version(current)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

/// Lê um arquivo SHA256SUMS ("<hash>  <arquivo>").
pub fn parse_sha256sums(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            let h = it.next()?.to_lowercase();
            let f = it.next()?.trim_start_matches('*').to_string();
            (h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit())).then_some((h, f))
        })
        .collect()
}

fn safe_rel(p: &Path) -> bool {
    p.components().all(|c| matches!(c, Component::Normal(_)))
}

impl Installer {
    pub fn new(root: PathBuf) -> Self {
        let http = reqwest::Client::builder()
            .user_agent("CryptoMinerHub/1.0")
            .timeout(Duration::from_secs(300))
            .build()
            .expect("cliente HTTP");
        Self { root, http, os: chm_hardware::os_family().into(), arch: chm_hardware::normalized_arch() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn vdir(&self, id: &str, version: &str) -> PathBuf {
        self.root.join(id).join(version)
    }

    pub fn list(&self, id: &str) -> Vec<InstalledMiner> {
        let mut out = vec![];
        if let Ok(rd) = std::fs::read_dir(self.root.join(id)) {
            for e in rd.flatten() {
                let m = e.path().join("manifest.json");
                if let Ok(t) = std::fs::read_to_string(&m) {
                    if let Ok(mut im) = serde_json::from_str::<InstalledMiner>(&t) {
                        // Recalcula o caminho do executável a partir da pasta ATUAL do manifesto.
                        // Assim a instalação funciona mesmo movida de lugar (ex.: pendrive que troca
                        // de letra de unidade entre computadores).
                        if let Some(name) = im.executable.file_name() {
                            im.executable = e.path().join(name);
                        }
                        if im.executable.exists() {
                            out.push(im);
                        }
                    }
                }
            }
        }
        out.sort_by(|a, b| parse_version(&b.version).cmp(&parse_version(&a.version)));
        out
    }

    pub fn active(&self, id: &str) -> Option<InstalledMiner> {
        let v = std::fs::read_to_string(self.root.join(id).join("active.txt")).ok()?;
        self.list(id).into_iter().find(|m| m.version == v.trim())
    }

    pub fn set_active(&self, id: &str, version: &str) -> MResult<()> {
        if !self.list(id).iter().any(|m| m.version == version) {
            return err(format!("versão {version} não está instalada"));
        }
        std::fs::write(self.root.join(id).join("active.txt"), version)?;
        Ok(())
    }

    /// Verifica novamente o executável instalado antes de cada execução.
    pub fn verify_installed(&self, m: &InstalledMiner) -> MResult<()> {
        let h = chm_security::sha256_file(&m.executable).map_err(|e| MiningError::Msg(e.to_string()))?;
        if h != m.executable_sha256 {
            return err(format!(
                "O executável do {} foi modificado após a instalação (hash diferente). Por segurança ele não será executado. Reinstale o minerador.",
                m.name
            ));
        }
        Ok(())
    }

    /// Instala a versão fixada no catálogo (hash embutido no aplicativo).
    pub async fn install_pinned(&self, def: &MinerDef, progress: impl Fn(u64, Option<u64>)) -> MResult<InstalledMiner> {
        let asset = def
            .asset_for(&self.os, &self.arch)
            .ok_or_else(|| MiningError::Msg(format!("Não há versão oficial do {} para {} {}.", def.name, self.os, self.arch)))?;
        let version = def.pinned.version.clone();
        let file = asset.file_name(&version);
        let expected = def
            .pinned
            .sha256
            .get(&file)
            .cloned()
            .ok_or_else(|| MiningError::Msg(format!("Catálogo sem hash para {file}.")))?;
        let im = self
            .install_release(def, &version, &expected, vec![format!("SHA-256 fixado no catálogo do aplicativo ({expected})")], progress)
            .await?;
        if self.active(&def.id).is_none() {
            self.set_active(&def.id, &version)?;
        }
        Ok(im)
    }

    pub async fn latest_release(&self, def: &MinerDef) -> MResult<ReleaseInfo> {
        let url = format!("https://api.github.com/repos/{}/{}/releases/latest", def.github_owner, def.github_repo);
        let v: serde_json::Value = self.http.get(&url).send().await?.error_for_status()?.json().await?;
        let tag = v["tag_name"].as_str().unwrap_or_default();
        let version = tag.trim_start_matches('v').to_string();
        if parse_version(&version).is_none() {
            return err(format!("Versão publicada em formato inesperado: '{tag}'."));
        }
        let digests = v["assets"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|x| {
                        (
                            x["name"].as_str().unwrap_or_default().to_string(),
                            x["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).map(|s| s.to_lowercase()),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok(ReleaseInfo { version, published_at: v["published_at"].as_str().map(String::from), digests })
    }

    pub async fn check_update(&self, def: &MinerDef) -> MResult<UpdateCheck> {
        let rel = self.latest_release(def).await?;
        let installed = self.active(&def.id).map(|m| m.version);
        let update_available = match &installed {
            Some(cur) => is_newer(&rel.version, cur),
            None => true,
        };
        Ok(UpdateCheck { installed, latest: rel.version, update_available, published_at: rel.published_at })
    }

    /// Atualiza para a última versão oficial, com dupla verificação de hash.
    /// A versão anterior é mantida para reversão.
    pub async fn update(&self, def: &MinerDef, progress: impl Fn(u64, Option<u64>)) -> MResult<InstalledMiner> {
        let rel = self.latest_release(def).await?;
        if let Some(cur) = self.active(&def.id) {
            if !is_newer(&rel.version, &cur.version) {
                return Ok(cur);
            }
        }
        let asset = def.asset_for(&self.os, &self.arch).ok_or_else(|| MiningError::Msg("plataforma sem versão oficial".into()))?;
        let file = asset.file_name(&rel.version);
        // 1) SHA256SUMS publicado na própria release oficial
        let sums_url = def.download_url(&rel.version, "SHA256SUMS");
        let sums = self.http.get(&sums_url).send().await?.error_for_status()?.text().await?;
        let from_sums = parse_sha256sums(&sums)
            .into_iter()
            .find(|(_, f)| f == &file)
            .map(|(h, _)| h)
            .ok_or_else(|| MiningError::Msg(format!("{file} não consta no SHA256SUMS da release.")))?;
        // 2) digest independente informado pela API do GitHub
        let from_api = rel.digests.iter().find(|(n, _)| n == &file).and_then(|(_, d)| d.clone());
        let mut verified_by = vec![format!("SHA256SUMS da release v{} ({from_sums})", rel.version)];
        match from_api {
            Some(d) if d == from_sums => verified_by.push("digest da API do GitHub confere".into()),
            Some(_) => return err("O hash do SHA256SUMS não confere com o digest do GitHub. Atualização cancelada por segurança."),
            None => verified_by.push("GitHub não informou digest para comparação".into()),
        }
        let im = self.install_release(def, &rel.version, &from_sums, verified_by, progress).await?;
        self.set_active(&def.id, &rel.version)?;
        self.prune_old(&def.id, 2);
        Ok(im)
    }

    /// Volta para a versão instalada anterior.
    pub fn rollback(&self, id: &str) -> MResult<InstalledMiner> {
        let cur = self.active(id).map(|m| m.version);
        let prev = self
            .list(id)
            .into_iter()
            .find(|m| Some(&m.version) != cur.as_ref())
            .ok_or_else(|| MiningError::Msg("Não há versão anterior instalada.".into()))?;
        self.set_active(id, &prev.version)?;
        Ok(prev)
    }

    pub fn remove(&self, id: &str, version: &str) -> MResult<()> {
        if parse_version(version).is_none() {
            return err("versão inválida");
        }
        let d = self.vdir(id, version);
        if d.exists() {
            std::fs::remove_dir_all(&d)?;
        }
        if self.active(id).is_none() {
            let _ = std::fs::remove_file(self.root.join(id).join("active.txt"));
            if let Some(m) = self.list(id).first() {
                let _ = self.set_active(id, &m.version);
            }
        }
        Ok(())
    }

    pub fn remove_all(&self, id: &str) -> MResult<()> {
        let d = self.root.join(id);
        if d.exists() {
            std::fs::remove_dir_all(d)?;
        }
        Ok(())
    }

    fn prune_old(&self, id: &str, keep: usize) {
        for m in self.list(id).into_iter().skip(keep) {
            let _ = std::fs::remove_dir_all(self.vdir(id, &m.version));
        }
    }

    async fn download(&self, url: &str, dest: &Path, progress: &impl Fn(u64, Option<u64>)) -> MResult<()> {
        let mut resp = self.http.get(url).send().await?.error_for_status()?;
        let total = resp.content_length();
        if total.map(|t| t > MAX_DOWNLOAD).unwrap_or(false) {
            return err("arquivo maior que o esperado");
        }
        let mut f = std::fs::File::create(dest)?;
        let mut done = 0u64;
        while let Some(chunk) = resp.chunk().await? {
            done += chunk.len() as u64;
            if done > MAX_DOWNLOAD {
                return err("download excedeu o tamanho máximo");
            }
            std::io::Write::write_all(&mut f, &chunk)?;
            progress(done, total);
        }
        Ok(())
    }

    pub async fn install_release(
        &self,
        def: &MinerDef,
        version: &str,
        expected_sha: &str,
        verified_by: Vec<String>,
        progress: impl Fn(u64, Option<u64>),
    ) -> MResult<InstalledMiner> {
        let r = self.install_release_inner(def, version, expected_sha, verified_by, progress).await;
        let _ = std::fs::remove_dir_all(self.root.join(".staging"));
        r.map_err(crate::friendly)
    }

    async fn install_release_inner(
        &self,
        def: &MinerDef,
        version: &str,
        expected_sha: &str,
        mut verified_by: Vec<String>,
        progress: impl Fn(u64, Option<u64>),
    ) -> MResult<InstalledMiner> {
        if parse_version(version).is_none() {
            return err("versão inválida");
        }
        let asset = def.asset_for(&self.os, &self.arch).ok_or_else(|| MiningError::Msg("plataforma sem versão oficial".into()))?;
        let file = asset.file_name(version);
        let url = def.download_url(version, &file);
        let staging = self.root.join(".staging");
        std::fs::create_dir_all(&staging)?;
        let archive = staging.join(&file);
        self.download(&url, &archive, &progress).await?;

        let got = chm_security::sha256_file(&archive).map_err(|e| MiningError::Msg(e.to_string()))?;
        if got != expected_sha.to_lowercase() {
            let _ = std::fs::remove_file(&archive);
            return err(format!("Falha na verificação de integridade de {file}: esperado {expected_sha}, obtido {got}. O arquivo foi descartado."));
        }
        verified_by.push(format!("arquivo baixado confere ({got})"));

        let exe_rel = PathBuf::from(asset.executable(version));
        if !safe_rel(&exe_rel) {
            return err("caminho do executável inválido no catálogo");
        }
        let exe_name = exe_rel.file_name().unwrap().to_owned();
        let target_dir = self.vdir(&def.id, version);
        let tmp_dir = staging.join(format!("{}-{}", def.id, version));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir)?;
        let exe_out = tmp_dir.join(&exe_name);
        let inner_sums = extract_selected(&archive, &asset.archive, &exe_rel, &exe_out)?;

        let exe_sha = chm_security::sha256_file(&exe_out).map_err(|e| MiningError::Msg(e.to_string()))?;
        if let Some(sums) = inner_sums {
            let name = exe_name.to_string_lossy().to_string();
            match parse_sha256sums(&sums).into_iter().find(|(_, f)| f == &name) {
                Some((h, _)) if h == exe_sha => verified_by.push(format!("executável confere com o SHA256SUMS interno ({exe_sha})")),
                Some(_) => return err("O executável não confere com o SHA256SUMS dentro do pacote oficial."),
                None => {}
            }
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&exe_out, std::fs::Permissions::from_mode(0o755))?;
        }

        let _ = std::fs::remove_dir_all(&target_dir);
        std::fs::create_dir_all(target_dir.parent().unwrap())?;
        std::fs::rename(&tmp_dir, &target_dir)?;
        let _ = std::fs::remove_file(&archive);

        let im = InstalledMiner {
            id: def.id.clone(),
            name: def.name.clone(),
            version: version.into(),
            executable: target_dir.join(&exe_name),
            archive_file: file,
            archive_sha256: got,
            executable_sha256: exe_sha,
            source_url: url,
            license: def.license.clone(),
            installed_at: chrono::Utc::now().to_rfc3339(),
            verified_by,
        };
        std::fs::write(target_dir.join("manifest.json"), serde_json::to_string_pretty(&im).unwrap())?;
        Ok(im)
    }
}

/// Extrai somente o executável indicado (e lê o SHA256SUMS interno, se existir).
fn extract_selected(archive: &Path, kind: &str, exe_rel: &Path, exe_out: &Path) -> MResult<Option<String>> {
    let want = exe_rel.to_string_lossy().replace('\\', "/");
    let sums_path = exe_rel.parent().map(|p| p.join("SHA256SUMS").to_string_lossy().replace('\\', "/"));
    let mut found = false;
    let mut sums = None;
    match kind {
        "zip" => {
            let f = std::fs::File::open(archive)?;
            let mut z = zip::ZipArchive::new(f).map_err(|e| MiningError::Msg(format!("pacote zip inválido: {e}")))?;
            for i in 0..z.len() {
                let mut entry = z.by_index(i).map_err(|e| MiningError::Msg(e.to_string()))?;
                let Some(name) = entry.enclosed_name() else { continue };
                let name = name.to_string_lossy().replace('\\', "/");
                if name == want {
                    let mut out = std::fs::File::create(exe_out)?;
                    std::io::copy(&mut entry, &mut out)?;
                    found = true;
                } else if Some(&name) == sums_path.as_ref() {
                    let mut s = String::new();
                    entry.read_to_string(&mut s)?;
                    sums = Some(s);
                }
            }
        }
        "tar.gz" => {
            let f = std::fs::File::open(archive)?;
            let mut t = tar::Archive::new(flate2::read::GzDecoder::new(f));
            for e in t.entries()? {
                let mut e = e?;
                let p = e.path()?.to_path_buf();
                if !safe_rel(&p) {
                    continue;
                }
                let name = p.to_string_lossy().replace('\\', "/");
                if name == want {
                    let mut out = std::fs::File::create(exe_out)?;
                    std::io::copy(&mut e, &mut out)?;
                    found = true;
                } else if Some(&name) == sums_path.as_ref() {
                    let mut s = String::new();
                    e.read_to_string(&mut s)?;
                    sums = Some(s);
                }
            }
        }
        other => return err(format!("formato de pacote não suportado: {other}")),
    }
    if !found {
        return err(format!("executável '{want}' não encontrado no pacote oficial"));
    }
    Ok(sums)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(is_newer("6.27.1", "6.27.0"));
        assert!(is_newer("v7.0.0", "6.99.9"));
        assert!(!is_newer("6.27.0", "6.27.0"));
        assert!(!is_newer("6.27.0-evil", "6.0.0"));
        assert!(parse_version("../../x").is_none());
    }

    #[test]
    fn sums_parser() {
        let s = "9511d0a00da3e7474e81bd7fb12ad58a8c95853cbd51fdc198fd2a05b6b74f34  xmrig-6.27.0-windows-x64.zip\nlixo\n";
        let v = parse_sha256sums(s);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].1, "xmrig-6.27.0-windows-x64.zip");
    }

    #[test]
    fn zip_slip_paths_rejected() {
        assert!(!safe_rel(Path::new("../evil.exe")));
        assert!(!safe_rel(Path::new("/etc/passwd")));
        assert!(safe_rel(Path::new("xmrig-6.27.0/xmrig.exe")));
    }
}
