// Tipos espelhando as estruturas do núcleo Rust (contratos IPC).

export type Profile = "economico" | "equilibrado" | "desempenho" | "personalizado";
export type UiMode = "simples" | "avancado";
export type MiningStateName = "stopped" | "starting" | "connecting" | "mining" | "paused" | "error" | "disconnected";

export interface AppSettings {
  first_run_done: boolean;
  ui_mode: UiMode;
  language: string;
  profile: Profile;
  custom: { threads_percent: number; priority: number; yield_cpu: boolean };
  thermal: {
    enabled: boolean;
    cpu_pause_c: number | null;
    cpu_resume_c: number | null;
    margin_below_critical_c: number;
    gpu_pause_c: number | null;
    gpu_resume_c: number | null;
  };
  stop_on_battery: boolean;
  refresh_interval_ms: number;
  auto_restart_on_crash: boolean;
  max_auto_restarts: number;
  energy: { country: string; currency: string; tariff_per_kwh: number | null; watts: number | null; hours_per_day: number };
  remote: { enabled: boolean; port: number };
  autostart: boolean;
  active_wallet_id: number | null;
  active_pool_id: string | null;
  active_server_index: number;
  worker_name: string;
  notify_desktop: boolean;
  hashrate_drop_alert_percent: number;
}

export interface TempReading { celsius: number | null; source: string | null; critical_celsius: number | null }
export interface GpuInfo { vendor: string; name: string; vram_mb: number | null; driver: string | null; cuda_available: boolean | null; opencl_loader_present: boolean | null; notes: string[] }
export interface HardwareReport {
  cpu: {
    vendor: string; brand: string; arch: string; physical_cores: number | null; logical_threads: number;
    current_frequency_mhz: number | null; max_frequency_mhz: number | null;
    features: { aes: boolean; avx2: boolean; list: string[] }; l2_cache_kb: number | null; l3_cache_kb: number | null;
  };
  gpus: GpuInfo[];
  memory: { total_mb: number; available_mb: number; used_mb: number; speed_mhz: number | null };
  os: { name: string; version: string; kernel: string; arch: string; family: string; hostname: string; notes: string[] };
  power: { has_battery: boolean | null; on_battery: boolean | null; battery_percent: number | null };
  temperature: TempReading;
  warnings: string[];
  detected_at: string;
}

export interface CoinCompat {
  coin_id: string; coin_name: string; symbol: string; algorithm: string;
  status: "compatible" | "limited" | "incompatible" | "monitor-only" | "planned";
  device: string; miners: string[]; reasons: string[]; warnings: string[]; memory_mode: string | null;
}

export interface Link { title: string; url: string }
export interface Coin {
  id: string; name: string; symbol: string; network: string; algorithm: string; consensus: string; hashrate_unit: string;
  block_time_seconds: number; atomic_decimals: number; status: string; devices: string[]; consumer_hardware_competitive: boolean;
  miners: string[]; pools: string[]; address_format: string;
  requirements: { ram_mb_fast: number | null; ram_mb_light: number | null; cpu_arch: string[]; cpu_features_recommended: string[]; notes: string[] };
  reward_info: string; network_data_sources: Link[]; price_sources: Link[]; docs: Link[]; configuration: string;
}
export interface PoolServer { host: string; port: number; tls: boolean; description: string; region?: string | null }
export interface Pool {
  id: string; coin: string; name: string; kind: "pool" | "p2pool" | "solo"; website: string; servers: PoolServer[];
  fee_percent: number | null; fee_source: string; min_payout: number | null; payout_scheme: string;
  api: { kind: string; base_url: string } | null; notes: string[]; verified_at: string; beginner_summary: string; custom: boolean;
}
export interface MinerDef { id: string; name: string; website: string; license: string; dev_fee_percent: number }
export interface Catalog { coins: Coin[]; pools: Pool[]; miners: MinerDef[]; sources: string[] }

export interface Wallet { id: number; name: string; coin: string; network: string; address: string; created_at: string }
export interface AddressCheck { valid: boolean; coin: string; network: string | null; kind: string | null; message: string; warnings: string[] }

export interface InstalledMiner {
  id: string; name: string; version: string; executable: string; archive_file: string; archive_sha256: string;
  executable_sha256: string; source_url: string; license: string; installed_at: string; verified_by: string[];
}
export interface MinerStatus {
  id: string; name: string; license: string; website: string; pinned_version: string; dev_fee_percent: number; dev_fee_note: string;
  installed: InstalledMiner[]; active: InstalledMiner | null; platform_supported: boolean;
}

export interface MinerStats {
  hashrate_10s: number | null; hashrate_60s: number | null; hashrate_15m: number | null; hashrate_session_avg: number | null;
  hashrate_max: number | null; shares_accepted: number; shares_rejected: number; reject_rate_percent: number | null;
  miner_uptime_s: number; pool_uptime_s: number; pool: string | null; ping_ms: number | null; pool_failures: number;
  difficulty: number | null; hugepages: [number, number] | null; threads: number | null; miner_version: string | null;
}
export interface LiveSample {
  cpu_usage_percent: number; memory_used_mb: number; memory_total_mb: number; cpu_temperature: TempReading;
  gpus: { name: string; usage_percent: number | null; temperature_c: number | null; power_w: number | null }[];
  power: { has_battery: boolean | null; on_battery: boolean | null; battery_percent: number | null }; at: string;
}
export interface LiveEstimate {
  kind: string; hashrate_used: number; coin_per_day: number; symbol: string; currency: string; fiat_per_day: number | null;
  energy_cost_day: number | null; result_day: number | null; pool_fee_percent: number | null; miner_fee_percent: number;
  price_source: string | null; network_source: string | null; data_updated_at: string | null; stale: boolean; note: string;
}
export interface MiningSnapshot {
  state: MiningStateName; state_label: string; pause_reasons: string[]; last_error: string | null;
  run: null | {
    miner_id: string; miner_name: string; version: string; executable: string; pid: number; started_at: string; coin: string; symbol: string;
    algorithm: string; pool_id: string; pool_name: string; pool_url: string; tls: boolean; worker: string; wallet_masked: string; profile: Profile; threads_hint_percent: number;
  };
  stats: MinerStats | null; system: LiveSample | null;
  thermal: { protection_enabled: boolean; sensor_available: boolean; temperature_c: number | null; pause_at_c: number | null; resume_at_c: number | null; source: string | null; message: string };
  session_id: number | null; auto_restarts: number; updated_at: string; estimate?: LiveEstimate; computer_name?: string;
}

export interface DataPoint<T> { value: T; source: string; fetched_at: string; unit: string; stale: boolean }
export interface MarketSnapshot {
  coin: string;
  price: DataPoint<{ brl: number | null; usd: number | null; eur: number | null }> | null;
  network: DataPoint<{ difficulty: number; height: number; block_reward: number; network_hashrate: number }> | null;
  errors: string[];
}

export interface CalcInput {
  hashrate_hs: number; network_difficulty: number; block_reward: number; coin_price: number | null; pool_fee_percent: number;
  miner_fee_percent: number; other_costs_per_day: number; watts: number; tariff_per_kwh: number; hours_per_day: number; hardware_cost: number | null;
}
export interface CalcResult {
  coin_per_day_gross: number; coin_per_day_net_of_fees: number; revenue_gross_day: number | null; pool_fees_day: number | null;
  miner_fees_day: number | null; operating_costs_day: number; energy_kwh_day: number; energy_cost_day: number; energy_cost_week: number;
  energy_cost_month: number; net_revenue_day: number | null; result_day: number | null; result_30d: number | null; result_90d: number | null;
  breakeven_tariff: number | null; breakeven_coin_price: number | null; payback_days: number | null; notes: string[];
}

export interface Bucket { period: string; avg_hashrate: number | null; max_hashrate: number | null; avg_cpu_usage: number | null; avg_cpu_temp: number | null; max_cpu_temp: number | null; avg_gpu_usage: number | null; avg_power_w: number | null; samples: number }
export interface SessionRecord {
  id: number; started_at: string; ended_at: string | null; coin: string; algorithm: string; miner: string; miner_version: string; pool_id: string; pool_host: string;
  wallet_id: number | null; profile: string; avg_hashrate: number | null; max_hashrate: number | null; shares_accepted: number; shares_rejected: number;
  shares_invalid: number; failures: number; max_temp_c: number | null; energy_kwh: number | null; estimated_coin: number | null; end_reason: string | null;
}
export interface Payment { pool_id: string; address: string; ts: string; amount: number; tx_hash: string }
export interface Sample { ts: string; hashrate: number | null; cpu_usage: number | null; cpu_temp_c: number | null; gpu_usage: number | null; power_w: number | null }
export interface EventRecord { id: number; ts: string; level: string; kind: string; message: string }
export interface Device { id: string; name: string; created_at: string; last_seen_at: string | null; revoked_at: string | null }
export interface PairingTicket { short_code: string; expires_at: string; qr_payload: string; hosts: string[]; port: number; fingerprint: string }
export interface BenchResult { hashrate: number; samples: number[]; seconds: number; threads: number | null; miner_version: string; threads_hint_percent: number }
export interface Report {
  generated_at: string; days: number; sessions: SessionRecord[]; daily: Bucket[]; hourly: Bucket[]; payments: Payment[];
  totals: { sessions: number; mining_hours: number; avg_hashrate: number | null; shares_accepted: number; shares_rejected: number; failures: number; estimated_coin: number; energy_kwh: number; paid_by_pool: number };
  disclaimer: string;
}
