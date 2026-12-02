//! Consultas específicas do Windows (WMI e registro). Cada consulta WMI roda
//! em uma thread própria, pois a conexão COM não pode ser compartilhada.

use serde::Deserialize;

fn on_thread<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    std::thread::spawn(f).join().ok()
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct VideoController {
    name: Option<String>,
    driver_version: Option<String>,
    adapter_compatibility: Option<String>,
    #[serde(rename = "PNPDeviceID")]
    pnp_device_id: Option<String>,
    #[serde(rename = "AdapterRAM")]
    adapter_ram: Option<u32>,
}

pub struct VideoInfo {
    pub name: String,
    pub driver: Option<String>,
    pub vendor: String,
    pub pnp: String,
    pub vram_bytes: Option<u64>,
}

/// VRAM real (64 bits) gravada pelo driver no registro, por descrição do adaptador.
fn registry_vram() -> Vec<(String, u64)> {
    use winreg::enums::HKEY_LOCAL_MACHINE;
    use winreg::RegKey;
    let mut out = vec![];
    let Ok(class) = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey("SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}")
    else {
        return out;
    };
    for name in class.enum_keys().flatten() {
        if !name.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let Ok(k) = class.open_subkey(&name) else { continue };
        let desc: String = k.get_value("DriverDesc").unwrap_or_default();
        if let Ok(v) = k.get_value::<u64, _>("HardwareInformation.qwMemorySize") {
            out.push((desc, v));
        } else if let Ok(raw) = k.get_raw_value("HardwareInformation.qwMemorySize") {
            if raw.bytes.len() >= 8 {
                let mut b = [0u8; 8];
                b.copy_from_slice(&raw.bytes[..8]);
                out.push((desc, u64::from_le_bytes(b)));
            }
        }
    }
    out
}

pub fn video_controllers() -> Vec<VideoInfo> {
    let list: Vec<VideoController> = on_thread(|| {
        wmi::WMIConnection::new()
            .and_then(|c| c.raw_query("SELECT Name, DriverVersion, AdapterCompatibility, PNPDeviceID, AdapterRAM FROM Win32_VideoController"))
            .unwrap_or_default()
    })
    .unwrap_or_default();
    let reg = registry_vram();
    list.into_iter()
        .filter(|v| v.name.is_some())
        .map(|v| {
            let name = v.name.unwrap_or_default();
            let vram = reg
                .iter()
                .find(|(d, _)| d == &name)
                .map(|(_, b)| *b)
                .or(v.adapter_ram.map(|r| r as u64));
            VideoInfo {
                name,
                driver: v.driver_version,
                vendor: v.adapter_compatibility.unwrap_or_default(),
                pnp: v.pnp_device_id.unwrap_or_default(),
                vram_bytes: vram,
            }
        })
        .collect()
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PhysMem {
    configured_clock_speed: Option<u32>,
    speed: Option<u32>,
}

pub fn memory_speed_mhz() -> Option<u32> {
    on_thread(|| {
        let v: Vec<PhysMem> = wmi::WMIConnection::new()
            .and_then(|c| c.raw_query("SELECT ConfiguredClockSpeed, Speed FROM Win32_PhysicalMemory"))
            .ok()?;
        v.iter().filter_map(|m| m.configured_clock_speed.or(m.speed)).filter(|s| *s > 0).max()
    })
    .flatten()
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Proc {
    max_clock_speed: Option<u32>,
}

pub fn cpu_max_clock_mhz() -> Option<u64> {
    on_thread(|| {
        let v: Vec<Proc> = wmi::WMIConnection::new()
            .and_then(|c| c.raw_query("SELECT MaxClockSpeed FROM Win32_Processor"))
            .ok()?;
        v.first().and_then(|p| p.max_clock_speed).map(|x| x as u64)
    })
    .flatten()
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct HwmSensor {
    name: Option<String>,
    value: Option<f32>,
    parent: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ThermalZone {
    current_temperature: Option<u32>,
    critical_trip_point: Option<u32>,
}

/// (temperatura °C, fonte, temperatura crítica °C)
pub fn cpu_temperature() -> Option<(f32, String, Option<f32>)> {
    on_thread(|| {
        // 1) LibreHardwareMonitor / OpenHardwareMonitor (se o usuário os executa com WMI ativo)
        for ns in ["ROOT\\LibreHardwareMonitor", "ROOT\\OpenHardwareMonitor"] {
            if let Ok(c) = wmi::WMIConnection::with_namespace_path(ns) {
                let v: Vec<HwmSensor> = c
                    .raw_query("SELECT Name, Value, Parent FROM Sensor WHERE SensorType='Temperature'")
                    .unwrap_or_default();
                let cpu: Vec<&HwmSensor> = v
                    .iter()
                    .filter(|s| s.parent.as_deref().map(|p| p.contains("cpu")).unwrap_or(false))
                    .collect();
                let pick = ["CPU Package", "Core (Tctl/Tdie)", "Core Average", "Core Max"]
                    .iter()
                    .find_map(|want| cpu.iter().find(|s| s.name.as_deref() == Some(*want)))
                    .or_else(|| cpu.first());
                if let Some(s) = pick {
                    if let Some(val) = s.value {
                        let src = ns.trim_start_matches("ROOT\\").to_string();
                        return Some((val, format!("{src} ({})", s.name.clone().unwrap_or_default()), None));
                    }
                }
            }
        }
        // 2) Zona térmica ACPI (normalmente exige administrador; é uma aproximação)
        if let Ok(c) = wmi::WMIConnection::with_namespace_path("ROOT\\WMI") {
            let v: Vec<ThermalZone> = c
                .raw_query("SELECT CurrentTemperature, CriticalTripPoint FROM MSAcpi_ThermalZoneTemperature")
                .unwrap_or_default();
            if let Some(z) = v.iter().filter_map(|z| z.current_temperature.map(|t| (t, z.critical_trip_point))).max_by_key(|x| x.0) {
                let c = z.0 as f32 / 10.0 - 273.15;
                let crit = z.1.map(|t| t as f32 / 10.0 - 273.15).filter(|x| *x > 40.0 && *x < 150.0);
                if c > 0.0 && c < 130.0 {
                    return Some((c, "Zona térmica ACPI (aproximação da placa-mãe)".into(), crit));
                }
            }
        }
        None
    })
    .flatten()
}
