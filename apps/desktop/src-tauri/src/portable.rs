//! Modo portátil (pendrive).
//!
//! Quando existe um arquivo `portable.marker` ao lado do executável, o aplicativo:
//! * guarda TODOS os dados ao lado do executável (`data/`), no próprio pendrive;
//! * usa o WebView2 embutido em `runtime/webview2/`, se presente (funciona em
//!   computadores sem o WebView2 instalado);
//! * lê `data/config.json` com a carteira, a pool e o perfil já definidos;
//! * se `auto_start` estiver ligado, começa a minerar assim que abre (sempre com
//!   a janela visível — nunca escondido);
//! * encerra a mineração quando o pendrive é removido.
//!
//! Este modo é feito para o DONO das máquinas usar nos SEUS próprios computadores.

use chm_core::profile::PerformanceProfile;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(|p| p.to_path_buf())
}

pub struct Layout {
    pub exe_dir: PathBuf,
    pub data_dir: PathBuf,
}

/// Detecta o modo portátil pela presença de `portable.marker` ao lado do executável.
pub fn detect() -> Option<Layout> {
    let dir = exe_dir()?;
    if dir.join("portable.marker").exists() {
        let data = dir.join("data");
        let _ = std::fs::create_dir_all(&data);
        Some(Layout { exe_dir: dir, data_dir: data })
    } else {
        None
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortableConfig {
    /// Começar a minerar assim que o aplicativo abre.
    #[serde(default)]
    pub auto_start: bool,
    #[serde(default = "default_coin")]
    pub coin_id: String,
    pub wallet_address: String,
    #[serde(default)]
    pub wallet_name: Option<String>,
    pub pool_id: String,
    #[serde(default)]
    pub server_index: usize,
    #[serde(default = "default_profile")]
    pub profile: PerformanceProfile,
    #[serde(default)]
    pub worker: Option<String>,
}

fn default_coin() -> String {
    "monero".into()
}
fn default_profile() -> PerformanceProfile {
    PerformanceProfile::Economico
}

pub fn load_config(data_dir: &Path) -> Option<PortableConfig> {
    let raw = std::fs::read_to_string(data_dir.join("config.json")).ok()?;
    // Remove o BOM do UTF-8 (Bloco de Notas/PowerShell o inserem) e espaços.
    let text = raw.trim_start_matches('\u{feff}').trim();
    match serde_json::from_str::<PortableConfig>(text) {
        Ok(c) if !c.wallet_address.trim().is_empty() => Some(c),
        _ => None,
    }
}

/// Define o WebView2 embutido ANTES de o Tauri criar a janela. Sem runtime embutido,
/// o aplicativo usa o WebView2 do próprio Windows (presente no Windows 10/11).
pub fn setup_webview2_env() {
    if std::env::var_os("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER").is_some() {
        return;
    }
    if let Some(dir) = exe_dir() {
        if dir.join("portable.marker").exists() {
            let rt = dir.join("runtime").join("webview2");
            if rt.join("msedgewebview2.exe").exists() {
                std::env::set_var("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER", &rt);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_uses_safe_defaults() {
        let c: PortableConfig = serde_json::from_str(r#"{"wallet_address":"4abc","pool_id":"supportxmr"}"#).unwrap();
        assert!(!c.auto_start, "início automático deve ser explícito");
        assert_eq!(c.coin_id, "monero");
        assert_eq!(c.profile, PerformanceProfile::Economico);
        assert_eq!(c.server_index, 0);
    }

    #[test]
    fn load_config_rejects_empty_wallet() {
        let d = std::env::temp_dir().join(format!("chm-portable-test-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("config.json"), r#"{"wallet_address":"   ","pool_id":"x"}"#).unwrap();
        assert!(load_config(&d).is_none());
        std::fs::write(d.join("config.json"), r#"{"wallet_address":"4abc","pool_id":"supportxmr","auto_start":true}"#).unwrap();
        assert!(load_config(&d).unwrap().auto_start);
        let _ = std::fs::remove_dir_all(&d);
    }
}

/// Encerra a mineração e sai quando o pendrive é removido (a raiz da unidade some
/// ou o próprio executável deixa de existir).
pub fn watch_removal<F: Fn() + Send + 'static>(exe_dir: PathBuf, on_removed: F) {
    std::thread::spawn(move || {
        let root = exe_dir.ancestors().last().map(|p| p.to_path_buf());
        loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
            let removed = !exe_dir.exists() || root.as_ref().map(|r| !r.exists()).unwrap_or(false);
            if removed {
                on_removed();
                // Dá um instante para o encerramento gravar o estado e então sai.
                std::thread::sleep(std::time::Duration::from_millis(1500));
                std::process::exit(0);
            }
        }
    });
}
