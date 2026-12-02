use serde::{Deserialize, Serialize};
use sysinfo::System;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CpuFeatures {
    pub aes: bool,
    pub sse2: bool,
    pub ssse3: bool,
    pub sse41: bool,
    pub avx: bool,
    pub avx2: bool,
    pub avx512f: bool,
    pub bmi2: bool,
    /// Lista legível das instruções detectadas.
    pub list: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CpuInfo {
    pub vendor: String,
    pub brand: String,
    pub arch: String,
    pub physical_cores: Option<usize>,
    pub logical_threads: usize,
    pub current_frequency_mhz: Option<u64>,
    pub max_frequency_mhz: Option<u64>,
    pub features: CpuFeatures,
    pub l2_cache_kb: Option<u64>,
    pub l3_cache_kb: Option<u64>,
}

pub fn detect(sys: &System) -> CpuInfo {
    let cpus = sys.cpus();
    let first = cpus.first();
    let (l2, l3) = caches();
    #[cfg(windows)]
    let max_freq = crate::win::cpu_max_clock_mhz();
    #[cfg(target_os = "linux")]
    let max_freq = std::fs::read_to_string("/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq")
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .map(|khz| khz / 1000);
    #[cfg(not(any(windows, target_os = "linux")))]
    let max_freq: Option<u64> = None;
    CpuInfo {
        vendor: first.map(|c| c.vendor_id().to_string()).unwrap_or_default(),
        brand: first.map(|c| c.brand().trim().to_string()).unwrap_or_default(),
        arch: crate::normalized_arch(),
        physical_cores: sys.physical_core_count(),
        logical_threads: cpus.len(),
        current_frequency_mhz: first.map(|c| c.frequency()).filter(|f| *f > 0),
        max_frequency_mhz: max_freq,
        features: features(),
        l2_cache_kb: l2,
        l3_cache_kb: l3,
    }
}

#[cfg(any(target_arch = "x86_64", target_arch = "x86"))]
pub fn features() -> CpuFeatures {
    use raw_cpuid::CpuId;
    let id = CpuId::new();
    let mut f = CpuFeatures::default();
    if let Some(fi) = id.get_feature_info() {
        f.aes = fi.has_aesni();
        f.sse2 = fi.has_sse2();
        f.ssse3 = fi.has_ssse3();
        f.sse41 = fi.has_sse41();
        f.avx = fi.has_avx();
    }
    if let Some(ef) = id.get_extended_feature_info() {
        f.avx2 = ef.has_avx2();
        f.avx512f = ef.has_avx512f();
        f.bmi2 = ef.has_bmi2();
    }
    for (on, name) in [
        (f.aes, "AES-NI"),
        (f.sse2, "SSE2"),
        (f.ssse3, "SSSE3"),
        (f.sse41, "SSE4.1"),
        (f.avx, "AVX"),
        (f.avx2, "AVX2"),
        (f.avx512f, "AVX-512F"),
        (f.bmi2, "BMI2"),
    ] {
        if on {
            f.list.push(name.into());
        }
    }
    f
}

#[cfg(target_arch = "aarch64")]
pub fn features() -> CpuFeatures {
    let mut f = CpuFeatures::default();
    f.aes = std::arch::is_aarch64_feature_detected!("aes");
    if f.aes {
        f.list.push("AES (ARMv8)".into());
    }
    if std::arch::is_aarch64_feature_detected!("neon") {
        f.list.push("NEON".into());
    }
    f
}

#[cfg(not(any(target_arch = "x86_64", target_arch = "x86", target_arch = "aarch64")))]
pub fn features() -> CpuFeatures {
    CpuFeatures::default()
}

#[cfg(any(target_arch = "x86_64", target_arch = "x86"))]
fn caches() -> (Option<u64>, Option<u64>) {
    use raw_cpuid::CpuId;
    let id = CpuId::new();
    let mut l2 = None;
    let mut l3 = None;
    if let Some(params) = id.get_cache_parameters() {
        for c in params {
            let size = (c.associativity() * c.physical_line_partitions() * c.coherency_line_size() * c.sets()) as u64 / 1024;
            match c.level() {
                2 => l2 = Some(size),
                3 => l3 = Some(size),
                _ => {}
            }
        }
    }
    if l2.is_none() && l3.is_none() {
        // AMD: folha estendida 0x8000_0006
        if let Some(c) = id.get_l2_l3_cache_and_tlb_info() {
            l2 = Some(c.l2cache_size() as u64);
            let l3kb = c.l3cache_size() as u64 * 512;
            if l3kb > 0 {
                l3 = Some(l3kb);
            }
        }
    }
    (l2, l3)
}

#[cfg(not(any(target_arch = "x86_64", target_arch = "x86")))]
fn caches() -> (Option<u64>, Option<u64>) {
    (None, None)
}
