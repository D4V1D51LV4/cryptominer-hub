use serde::{Deserialize, Serialize};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GpuInfo {
    /// NVIDIA | AMD | Intel | Outro
    pub vendor: String,
    pub name: String,
    pub vram_mb: Option<u64>,
    pub driver: Option<String>,
    /// Driver NVIDIA com nvidia-smi presente (CUDA disponível pelo driver).
    pub cuda_available: Option<bool>,
    /// Carregador OpenCL presente no sistema (não garante plataforma funcional).
    pub opencl_loader_present: Option<bool>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GpuLive {
    pub name: String,
    pub usage_percent: Option<f32>,
    pub temperature_c: Option<f32>,
    pub power_w: Option<f32>,
}

pub fn vendor_from(text: &str) -> String {
    let t = text.to_lowercase();
    if t.contains("nvidia") || t.contains("ven_10de") || t.contains("0x10de") {
        "NVIDIA".into()
    } else if t.contains("amd") || t.contains("advanced micro") || t.contains("ati ") || t.contains("radeon") || t.contains("ven_1002") || t.contains("0x1002") {
        "AMD".into()
    } else if t.contains("intel") || t.contains("ven_8086") || t.contains("0x8086") {
        "Intel".into()
    } else {
        "Outro".into()
    }
}

pub(crate) fn hidden_command(program: &str) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: evita abrir janela de console para ferramentas de consulta.
        c.creation_flags(0x0800_0000);
    }
    c
}

/// Consulta nvidia-smi (ferramenta oficial do driver NVIDIA), se instalado.
pub fn nvidia_smi() -> Option<Vec<Vec<String>>> {
    let out = hidden_command("nvidia-smi")
        .args([
            "--query-gpu=name,memory.total,driver_version,temperature.gpu,utilization.gpu,power.draw",
            "--format=csv,noheader,nounits",
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    Some(
        text.lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| l.split(',').map(|s| s.trim().to_string()).collect())
            .collect(),
    )
}

fn parse_f32(s: Option<&String>) -> Option<f32> {
    s.and_then(|v| v.parse::<f32>().ok())
}

pub fn live() -> Vec<GpuLive> {
    nvidia_smi()
        .unwrap_or_default()
        .into_iter()
        .map(|r| GpuLive {
            name: r.first().cloned().unwrap_or_default(),
            usage_percent: parse_f32(r.get(4)),
            temperature_c: parse_f32(r.get(3)),
            power_w: parse_f32(r.get(5)),
        })
        .collect()
}

fn opencl_loader() -> bool {
    #[cfg(windows)]
    {
        let sys = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        std::path::Path::new(&sys).join("System32").join("OpenCL.dll").exists()
    }
    #[cfg(not(windows))]
    {
        [
            "/usr/lib/x86_64-linux-gnu/libOpenCL.so.1",
            "/usr/lib/libOpenCL.so.1",
            "/usr/lib64/libOpenCL.so.1",
            "/usr/lib/aarch64-linux-gnu/libOpenCL.so.1",
        ]
        .iter()
        .any(|p| std::path::Path::new(p).exists())
    }
}

fn notes_for(vendor: &str) -> Vec<String> {
    let mut n = vec!["RandomX (Monero) foi feito para CPU: GPUs têm desempenho e eficiência ruins neste algoritmo, por isso o aplicativo minera Monero apenas na CPU.".to_string()];
    match vendor {
        "Intel" => n.push("GPUs Intel integradas não são suportadas pelos mineradores de GPU do XMRig.".into()),
        "NVIDIA" => n.push("GPU NVIDIA detectada. Perfis de GPU (outros algoritmos) estão previstos na arquitetura, mas ainda não foram validados nesta versão.".into()),
        "AMD" => n.push("GPU AMD detectada. Perfis de GPU (outros algoritmos) estão previstos na arquitetura, mas ainda não foram validados nesta versão.".into()),
        _ => {}
    }
    n
}

pub fn detect() -> Vec<GpuInfo> {
    let ocl = Some(opencl_loader());
    let smi = nvidia_smi();
    #[allow(unused_mut)]
    let mut gpus: Vec<GpuInfo> = Vec::new();

    #[cfg(windows)]
    {
        for g in crate::win::video_controllers() {
            let vendor = vendor_from(&format!("{} {} {}", g.vendor, g.name, g.pnp));
            gpus.push(GpuInfo {
                notes: notes_for(&vendor),
                cuda_available: Some(vendor == "NVIDIA" && smi.is_some()),
                vendor,
                name: g.name,
                vram_mb: g.vram_bytes.map(|b| b / 1024 / 1024),
                driver: g.driver,
                opencl_loader_present: ocl,
            });
        }
    }
    #[cfg(target_os = "linux")]
    {
        gpus.extend(linux_drm(ocl, smi.is_some()));
    }

    // Enriquecer com nvidia-smi (VRAM e driver precisos).
    if let Some(rows) = smi {
        for r in rows {
            let name = r.first().cloned().unwrap_or_default();
            let vram = r.get(1).and_then(|v| v.parse::<u64>().ok());
            let driver = r.get(2).cloned();
            if let Some(g) = gpus.iter_mut().find(|g| g.vendor == "NVIDIA" && (g.name.contains(&name) || name.contains(&g.name) || g.name.is_empty())) {
                g.vram_mb = vram.or(g.vram_mb);
                g.driver = driver.or(g.driver.clone());
                if g.name.is_empty() {
                    g.name = name;
                }
            } else {
                gpus.push(GpuInfo {
                    vendor: "NVIDIA".into(),
                    name,
                    vram_mb: vram,
                    driver,
                    cuda_available: Some(true),
                    opencl_loader_present: ocl,
                    notes: notes_for("NVIDIA"),
                });
            }
        }
    }
    gpus
}

#[cfg(target_os = "linux")]
fn linux_drm(ocl: Option<bool>, has_smi: bool) -> Vec<GpuInfo> {
    let mut out = vec![];
    let Ok(rd) = std::fs::read_dir("/sys/class/drm") else { return out };
    let mut seen = std::collections::BTreeSet::new();
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if !name.starts_with("card") || name.contains('-') {
            continue;
        }
        let dev = e.path().join("device");
        let vendor_id = std::fs::read_to_string(dev.join("vendor")).unwrap_or_default();
        let device_id = std::fs::read_to_string(dev.join("device")).unwrap_or_default();
        let key = format!("{}{}", vendor_id.trim(), device_id.trim());
        if !seen.insert(key) {
            continue;
        }
        let vendor = vendor_from(&vendor_id);
        let vram = std::fs::read_to_string(dev.join("mem_info_vram_total"))
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok())
            .map(|b| b / 1024 / 1024);
        let driver = std::fs::read_link(dev.join("driver"))
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()));
        out.push(GpuInfo {
            notes: notes_for(&vendor),
            cuda_available: Some(vendor == "NVIDIA" && has_smi),
            name: format!("{} GPU (PCI {}:{})", vendor, vendor_id.trim(), device_id.trim()),
            vendor,
            vram_mb: vram,
            driver,
            opencl_loader_present: ocl,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vendors() {
        assert_eq!(vendor_from("Intel(R) Iris(R) Xe Graphics"), "Intel");
        assert_eq!(vendor_from("NVIDIA GeForce RTX 3060"), "NVIDIA");
        assert_eq!(vendor_from("AMD Radeon RX 6600"), "AMD");
        assert_eq!(vendor_from("PCI\\VEN_10DE&DEV_2504"), "NVIDIA");
    }
}
