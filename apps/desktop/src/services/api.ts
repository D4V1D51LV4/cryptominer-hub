// Camada de serviços: única porta de entrada para o núcleo Rust (IPC Tauri).
import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
import type * as T from "./types";

export const api = {
  appInfo: () => invoke<any>("app_info"),
  getSettings: () => invoke<T.AppSettings>("get_settings"),
  saveSettings: (settings: T.AppSettings) => invoke<T.AppSettings>("save_settings", { settings }),
  detectHardware: (force = false) => invoke<T.HardwareReport>("detect_hardware", { force }),
  compatibility: () => invoke<T.CoinCompat[]>("compatibility"),
  catalog: () => invoke<T.Catalog>("get_catalog"),
  reloadCatalog: () => invoke<T.Catalog>("reload_catalog"),
  validateAddress: (coinId: string, address: string) => invoke<T.AddressCheck>("validate_address", { coinId, address }),
  wallets: () => invoke<T.Wallet[]>("wallets_list"),
  walletAdd: (name: string, coinId: string, address: string) => invoke<T.Wallet>("wallet_add", { name, coinId, address }),
  walletRename: (id: number, name: string) => invoke<void>("wallet_rename", { id, name }),
  walletDelete: (id: number) => invoke<void>("wallet_delete", { id }),
  poolAddCustom: (input: any) => invoke<T.Pool>("pool_add_custom", { input }),
  poolDeleteCustom: (id: string) => invoke<void>("pool_delete_custom", { id }),
  poolTest: (host: string, port: number) => invoke<number>("pool_test", { host, port }),
  miners: () => invoke<T.MinerStatus[]>("miners_status"),
  minerInstall: (id: string) => invoke<T.InstalledMiner>("miner_install", { id }),
  minerCheckUpdate: (id: string) => invoke<{ installed: string | null; latest: string; update_available: boolean; published_at: string | null }>("miner_check_update", { id }),
  minerUpdate: (id: string) => invoke<T.InstalledMiner>("miner_update", { id }),
  minerRollback: (id: string) => invoke<T.InstalledMiner>("miner_rollback", { id }),
  minerRemove: (id: string, version?: string) => invoke<void>("miner_remove", { id, version: version ?? null }),
  start: (params: { coin_id: string; wallet_id: number; pool_id: string; server_index: number; profile: T.Profile; worker?: string | null }) =>
    invoke<void>("start_mining", { params }),
  pause: () => invoke<void>("pause_mining"),
  resume: () => invoke<string[]>("resume_mining"),
  stop: () => invoke<void>("stop_mining"),
  restart: () => invoke<void>("restart_mining"),
  snapshot: () => invoke<T.MiningSnapshot>("mining_snapshot"),
  logs: (max = 300) => invoke<string[]>("miner_logs", { max }),
  market: (force = false) => invoke<T.MarketSnapshot>("market_snapshot", { force }),
  calculate: (input: T.CalcInput) => invoke<T.CalcResult>("calculate", { input }),
  benchmark: (profile: T.Profile) => invoke<T.BenchResult>("run_benchmark", { profile }),
  latestBenchmark: () => invoke<{ ts: string; hashrate: number; threads_pct: number; version: string } | null>("latest_benchmark"),
  history: (days: number) => invoke<{ hourly: T.Bucket[]; daily: T.Bucket[]; sessions: T.SessionRecord[]; payments: T.Payment[]; recent: T.Sample[] }>("history", { days }),
  reportData: (days: number) => invoke<T.Report>("report_data", { days }),
  exportReport: (days: number, format: "csv" | "xlsx", path: string) => invoke<string>("export_report", { days, format, path }),
  saveFileBase64: (path: string, data: string) => invoke<string>("save_file_base64", { path, data }),
  poolRewards: (walletId: number, poolId: string) => invoke<any>("pool_rewards", { walletId, poolId }),
  events: (limit = 200) => invoke<T.EventRecord[]>("events_list", { limit }),
  remoteStatus: () => invoke<{ enabled: boolean; running: boolean; port: number | null; fingerprint: string | null; hosts: string[] }>("remote_status"),
  remoteEnable: (enabled: boolean) => invoke<any>("remote_enable", { enabled }),
  pairingStart: () => invoke<T.PairingTicket>("pairing_start"),
  pairingCancel: () => invoke<void>("pairing_cancel"),
  pairingAnswer: (requestId: string, approve: boolean) => invoke<void>("pairing_answer", { requestId, approve }),
  devices: () => invoke<T.Device[]>("devices_list"),
  deviceRevoke: (id: string) => invoke<boolean>("device_revoke", { id }),
};

export function on<P>(event: string, cb: (payload: P) => void): Promise<UnlistenFn> {
  return listen<P>(event, (e) => cb(e.payload));
}

export function errMsg(e: unknown): string {
  if (typeof e === "string") return e;
  if (e && typeof e === "object" && "message" in e) return String((e as any).message);
  return String(e);
}
