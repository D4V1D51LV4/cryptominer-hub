use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct PowerInfo {
    pub has_battery: Option<bool>,
    /// `Some(true)` = funcionando só na bateria.
    pub on_battery: Option<bool>,
    pub battery_percent: Option<u8>,
}

#[cfg(windows)]
pub fn read() -> PowerInfo {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut s: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    let ok = unsafe { GetSystemPowerStatus(&mut s) };
    if ok == 0 {
        return PowerInfo::default();
    }
    let has_battery = match s.BatteryFlag {
        255 => None,
        f if f & 128 != 0 => Some(false),
        _ => Some(true),
    };
    let on_battery = match s.ACLineStatus {
        0 => Some(true),
        1 => Some(false),
        _ => None,
    };
    PowerInfo {
        has_battery,
        on_battery: if has_battery == Some(false) { Some(false) } else { on_battery },
        battery_percent: if s.BatteryLifePercent <= 100 { Some(s.BatteryLifePercent) } else { None },
    }
}

#[cfg(target_os = "linux")]
pub fn read() -> PowerInfo {
    let mut info = PowerInfo { has_battery: Some(false), on_battery: None, battery_percent: None };
    let Ok(rd) = std::fs::read_dir("/sys/class/power_supply") else { return PowerInfo::default() };
    let mut mains_online: Option<bool> = None;
    for e in rd.flatten() {
        let p = e.path();
        let kind = std::fs::read_to_string(p.join("type")).unwrap_or_default();
        match kind.trim() {
            "Battery" => {
                info.has_battery = Some(true);
                info.battery_percent = std::fs::read_to_string(p.join("capacity")).ok().and_then(|s| s.trim().parse().ok());
            }
            "Mains" => {
                let on = std::fs::read_to_string(p.join("online")).map(|s| s.trim() == "1").unwrap_or(false);
                mains_online = Some(mains_online.unwrap_or(false) || on);
            }
            _ => {}
        }
    }
    info.on_battery = match (info.has_battery, mains_online) {
        (Some(true), Some(m)) => Some(!m),
        (Some(false), _) => Some(false),
        _ => None,
    };
    info
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn read() -> PowerInfo {
    PowerInfo::default()
}
