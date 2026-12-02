import { useState } from "react";
import { api } from "../services/api";
import { Alert, Card, useLoad } from "../components/ui";
import { fmtDate, fmtHashrate, fmtTemp } from "../lib/format";
import type { CoinCompat } from "../services/types";
import { t } from "../i18n";

export function compatTag(c: CoinCompat) {
  const m: Record<string, [string, string]> = {
    compatible: ["reg", "compatível"], limited: ["est", "com limitações"], incompatible: ["red", "incompatível"],
    "monitor-only": ["muted", "só monitoramento (ASIC)"], planned: ["muted", "previsto"],
  };
  const [cls, txt] = m[c.status] ?? ["muted", c.status];
  return <span className={`tag ${cls}`}>{txt}</span>;
}

export default function HardwarePage() {
  const [force, setForce] = useState(0);
  const hw = useLoad(() => api.detectHardware(force > 0), [force]);
  const compat = useLoad(() => api.compatibility(), [force]);
  const bench = useLoad(() => api.latestBenchmark(), []);
  const h = hw.data;
  return (
    <div className="stack" style={{ gap: 14 }}>
      <div className="page-head">
        <div><h1>{t("nav.hardware")}</h1><p className="subtitle">Análise automática. Nenhuma mineração é executada aqui.</p></div>
        <button className="btn" onClick={() => setForce((x) => x + 1)}>Analisar novamente</button>
      </div>
      {hw.error && <Alert kind="err">{hw.error}</Alert>}
      {!h ? <p className="muted">Analisando…</p> : (
        <>
          {h.warnings.map((w) => <Alert key={w} kind="warn">{w}</Alert>)}
          <div className="grid g2">
            <Card title="Processador">
              <table><tbody>
                <tr><th>Modelo</th><td>{h.cpu.brand}</td></tr>
                <tr><th>Fabricante</th><td>{h.cpu.vendor}</td></tr>
                <tr><th>Arquitetura</th><td>{h.cpu.arch}</td></tr>
                <tr><th>Núcleos / threads</th><td>{h.cpu.physical_cores ?? "—"} / {h.cpu.logical_threads}</td></tr>
                <tr><th>Frequência</th><td>{h.cpu.current_frequency_mhz ?? "—"} MHz (máx. {h.cpu.max_frequency_mhz ?? "—"} MHz)</td></tr>
                <tr><th>Cache L2 / L3</th><td>{h.cpu.l2_cache_kb ?? "—"} KB / {h.cpu.l3_cache_kb ?? "—"} KB</td></tr>
                <tr><th>AES</th><td>{h.cpu.features.aes ? <span className="ok-text">sim</span> : <span className="err-text">não</span>}</td></tr>
                <tr><th>Instruções</th><td className="small">{h.cpu.features.list.join(", ")}</td></tr>
                <tr><th>Temperatura</th><td>{fmtTemp(h.temperature.celsius)} {h.temperature.source && <span className="small muted">({h.temperature.source})</span>}</td></tr>
                <tr><th>Capacidade medida</th><td>{bench.data ? `${fmtHashrate(bench.data.hashrate)} em RandomX (${bench.data.threads_pct}% das threads, ${fmtDate(bench.data.ts)})` : <span className="muted">ainda não medida (Mineração → Medir desempenho)</span>}</td></tr>
              </tbody></table>
            </Card>
            <Card title="Memória e sistema">
              <table><tbody>
                <tr><th>RAM total</th><td>{(h.memory.total_mb / 1024).toFixed(1)} GB</td></tr>
                <tr><th>RAM disponível</th><td>{(h.memory.available_mb / 1024).toFixed(1)} GB</td></tr>
                <tr><th>Velocidade</th><td>{h.memory.speed_mhz ? `${h.memory.speed_mhz} MT/s` : "não identificada"}</td></tr>
                <tr><th>Exigida (Monero)</th><td>≈2,4 GB livres no modo rápido; ≈0,5 GB no modo leve</td></tr>
                <tr><th>Sistema</th><td>{h.os.version || h.os.name} ({h.os.kernel})</td></tr>
                <tr><th>Arquitetura</th><td>{h.os.arch}</td></tr>
                <tr><th>Nome</th><td>{h.os.hostname}</td></tr>
                <tr><th>Energia</th><td>{h.power.has_battery ? `Notebook — ${h.power.on_battery ? "na bateria" : "na tomada"} (${h.power.battery_percent ?? "?"}%)` : "Sem bateria (desktop)"}</td></tr>
              </tbody></table>
              <ul className="small muted">{h.os.notes.map((n) => <li key={n}>{n}</li>)}</ul>
            </Card>
          </div>
          <Card title="Placas de vídeo">
            {h.gpus.length === 0 && <p className="muted">Nenhuma GPU identificada.</p>}
            {h.gpus.map((g) => (
              <div key={g.name} style={{ marginBottom: 10 }}>
                <b>{g.name}</b> <span className="tag muted">{g.vendor}</span>
                <div className="small muted">VRAM: {g.vram_mb ? `${g.vram_mb} MB` : "—"} · Driver: {g.driver ?? "—"} · CUDA: {g.cuda_available ? "sim" : "não"} · Carregador OpenCL: {g.opencl_loader_present ? "presente" : "ausente"}</div>
                {g.notes.map((n) => <div key={n} className="small">• {n}</div>)}
              </div>
            ))}
          </Card>
          <Card title="Moedas e algoritmos para este computador">
            {compat.data?.map((c) => (
              <div key={c.coin_id} style={{ padding: "8px 0", borderBottom: "1px solid var(--border)" }}>
                <div className="row between"><b>{c.coin_name} ({c.symbol}) — {c.algorithm} · {c.device}</b>{compatTag(c)}</div>
                <div className="small">Mineradores: {c.miners.join(", ") || "—"} {c.memory_mode && `· modo de memória: ${c.memory_mode === "fast" ? "rápido" : "leve"}`}</div>
                {c.reasons.map((r) => <div key={r} className="small muted">• {r}</div>)}
                {c.warnings.map((r) => <div key={r} className="small warn-text">• {r}</div>)}
              </div>
            ))}
          </Card>
          <p className="small muted">Análise de {fmtDate(h.detected_at)}.</p>
        </>
      )}
    </div>
  );
}
