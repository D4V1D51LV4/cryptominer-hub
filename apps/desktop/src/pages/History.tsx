import { useState } from "react";
import { Bar, BarChart, CartesianGrid, Line, LineChart, ResponsiveContainer, Tooltip, XAxis, YAxis, Legend } from "recharts";
import { save } from "@tauri-apps/plugin-dialog";
import { api } from "../services/api";
import { Alert, Card, useAction, useLoad } from "../components/ui";
import { fmtCoin, fmtDate, fmtDuration, fmtHashrate, fmtNum } from "../lib/format";
import { reportPdfBase64 } from "../lib/pdf";
import { t } from "../i18n";

const axis = { stroke: "#8b98a9", fontSize: 11 };
const tip = { contentStyle: { background: "#161e29", border: "1px solid #263345" } };

function Chart({ data, keys, fmt }: { data: any[]; keys: { k: string; name: string; color: string }[]; fmt?: (v: any) => string }) {
  if (!data.length) return <p className="small muted">Sem dados no período.</p>;
  return (
    <div style={{ height: 200 }}>
      <ResponsiveContainer>
        <LineChart data={data}>
          <CartesianGrid stroke="#263345" strokeDasharray="3 3" />
          <XAxis dataKey="period" {...axis} minTickGap={30} />
          <YAxis {...axis} tickFormatter={fmt} width={75} />
          <Tooltip {...tip} formatter={(v: any) => (fmt ? fmt(v) : fmtNum(v))} />
          <Legend />
          {keys.map((k) => <Line key={k.k} dataKey={k.k} name={k.name} stroke={k.color} dot={false} connectNulls isAnimationActive={false} />)}
        </LineChart>
      </ResponsiveContainer>
    </div>
  );
}

export default function HistoryPage() {
  const [days, setDays] = useState(7);
  const h = useLoad(() => api.history(days), [days]);
  const ev = useLoad(() => api.events(100), []);
  const { busy, error, run } = useAction();
  const [done, setDone] = useState<string | null>(null);
  const d = h.data;
  const hourly = (d?.hourly ?? []).map((b) => ({ ...b, period: b.period.slice(5).replace("T", " ") + "h" }));
  const daily = d?.daily ?? [];
  const sessions = d?.sessions ?? [];
  const estByDay = Object.values(
    sessions.reduce((acc: any, s) => {
      const k = s.started_at.slice(0, 10);
      acc[k] = acc[k] ?? { period: k, est: 0 };
      acc[k].est += s.estimated_coin ?? 0;
      return acc;
    }, {})
  ).sort((a: any, b: any) => a.period.localeCompare(b.period));
  const pays = (d?.payments ?? []).map((p) => ({ period: p.ts.slice(0, 10), amount: p.amount })).reverse();

  async function exp(fmt: "csv" | "xlsx" | "pdf") {
    const path = await save({ defaultPath: `cryptominer-hub-relatorio.${fmt}`, filters: [{ name: fmt.toUpperCase(), extensions: [fmt] }] });
    if (!path) return;
    if (fmt === "pdf") {
      const r = await api.reportData(days);
      setDone(await api.saveFileBase64(path, reportPdfBase64(r)));
    } else {
      setDone(await api.exportReport(days, fmt, path));
    }
  }

  return (
    <div className="stack" style={{ gap: 14 }}>
      <div className="page-head">
        <div><h1>{t("nav.history")}</h1><p className="subtitle">Registros locais deste computador (banco SQLite).</p></div>
        <div className="row">
          <select value={days} onChange={(e) => setDays(Number(e.target.value))}>
            <option value={1}>Últimas 24 h</option><option value={7}>7 dias</option><option value={30}>30 dias</option><option value={90}>90 dias</option>
          </select>
          <button className="btn" disabled={busy} onClick={() => run(() => exp("csv"))}>Exportar CSV</button>
          <button className="btn" disabled={busy} onClick={() => run(() => exp("xlsx"))}>Exportar XLSX</button>
          <button className="btn" disabled={busy} onClick={() => run(() => exp("pdf"))}>Exportar PDF</button>
        </div>
      </div>
      {error && <Alert kind="err">{error}</Alert>}
      {done && <Alert kind="ok">Relatório salvo em {done}</Alert>}
      <div className="grid g2">
        <Card title="Hashrate por hora"><Chart data={hourly} keys={[{ k: "avg_hashrate", name: "médio", color: "#3b82f6" }, { k: "max_hashrate", name: "máximo", color: "#22c55e" }]} fmt={fmtHashrate} /></Card>
        <Card title="Hashrate por dia"><Chart data={daily} keys={[{ k: "avg_hashrate", name: "médio", color: "#3b82f6" }]} fmt={fmtHashrate} /></Card>
        <Card title="Temperatura da CPU"><Chart data={hourly} keys={[{ k: "avg_cpu_temp", name: "média °C", color: "#eab308" }, { k: "max_cpu_temp", name: "máx °C", color: "#ef4444" }]} /></Card>
        <Card title="Utilização da CPU e GPU (%)"><Chart data={hourly} keys={[{ k: "avg_cpu_usage", name: "CPU", color: "#3b82f6" }, { k: "avg_gpu_usage", name: "GPU", color: "#a855f7" }]} /></Card>
        <Card title="Consumo energético (W, quando há leitura)"><Chart data={hourly} keys={[{ k: "avg_power_w", name: "W", color: "#f97316" }]} /></Card>
        <Card title="Rentabilidade estimada por dia (XMR, projeção)">
          {estByDay.length ? (
            <div style={{ height: 200 }}><ResponsiveContainer><BarChart data={estByDay as any[]}><CartesianGrid stroke="#263345" strokeDasharray="3 3" /><XAxis dataKey="period" {...axis} /><YAxis {...axis} width={75} /><Tooltip {...tip} formatter={(v: any) => fmtCoin(v)} /><Bar dataKey="est" name="estimado" fill="#eab308" /></BarChart></ResponsiveContainer></div>
          ) : <p className="small muted">Sem sessões no período.</p>}
        </Card>
        <Card title="Histórico de pagamentos (registrado pela pool)">
          {pays.length ? (
            <div style={{ height: 200 }}><ResponsiveContainer><BarChart data={pays}><CartesianGrid stroke="#263345" strokeDasharray="3 3" /><XAxis dataKey="period" {...axis} /><YAxis {...axis} width={75} /><Tooltip {...tip} formatter={(v: any) => fmtCoin(v)} /><Bar dataKey="amount" name="pago" fill="#22c55e" /></BarChart></ResponsiveContainer></div>
          ) : <p className="small muted">Nenhum pagamento registrado pela pool ainda.</p>}
        </Card>
      </div>
      <Card title="Sessões">
        <table>
          <thead><tr><th>Início</th><th>Duração</th><th>Moeda / algoritmo</th><th>Minerador</th><th>Pool</th><th>Perfil</th><th>H/s médio</th><th>Shares</th><th>Falhas</th><th>Temp. máx</th><th>Estimado</th><th>Fim</th></tr></thead>
          <tbody>
            {sessions.map((s) => {
              const dur = s.ended_at ? (new Date(s.ended_at).getTime() - new Date(s.started_at).getTime()) / 1000 : null;
              return (
                <tr key={s.id}>
                  <td className="small">{fmtDate(s.started_at)}</td>
                  <td className="small">{dur != null ? fmtDuration(dur) : "em andamento"}</td>
                  <td className="small">{s.coin} / {s.algorithm}</td>
                  <td className="small">{s.miner} {s.miner_version}</td>
                  <td className="small">{s.pool_host}</td>
                  <td className="small">{s.profile}</td>
                  <td>{fmtHashrate(s.avg_hashrate)}</td>
                  <td className="small">{s.shares_accepted} / {s.shares_rejected}</td>
                  <td>{s.failures}</td>
                  <td>{s.max_temp_c != null ? `${fmtNum(s.max_temp_c, 0)} °C` : "—"}</td>
                  <td className="small">{s.estimated_coin != null ? fmtCoin(s.estimated_coin) : "—"}</td>
                  <td className="small">{s.end_reason ?? ""}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
        {!sessions.length && <p className="muted">Nenhuma sessão registrada.</p>}
      </Card>
      <Card title="Eventos recentes">
        <table><tbody>
          {ev.data?.map((e) => <tr key={e.id}><td className="small">{fmtDate(e.ts)}</td><td><span className={`tag ${e.level === "error" ? "red" : e.level === "warning" ? "est" : "muted"}`}>{e.kind}</span></td><td className="small">{e.message}</td></tr>)}
        </tbody></table>
      </Card>
    </div>
  );
}
