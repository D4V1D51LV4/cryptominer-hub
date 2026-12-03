import { useEffect, useRef, useState } from "react";
import { Area, AreaChart, CartesianGrid, ResponsiveContainer, Tooltip, XAxis, YAxis } from "recharts";
import { useApp } from "../context";
import { api } from "../services/api";
import { Alert, Card, Confirm, Stat, StatusBadge, useAction } from "../components/ui";
import { fmtCoin, fmtDate, fmtDuration, fmtHashrate, fmtMoney, fmtNum, fmtTemp } from "../lib/format";
import { t } from "../i18n";

export function MiningControls() {
  const { snapshot, settings, go } = useApp();
  const { busy, error, run } = useAction();
  const [confirmStop, setConfirmStop] = useState(false);
  const running = snapshot && snapshot.state !== "stopped" && !(snapshot.state === "error" && !snapshot.run);
  const canQuick = settings.active_wallet_id && settings.active_pool_id;
  return (
    <div className="stack">
      <div className="row">
        {!running ? (
          canQuick ? (
            <button className="btn green big" disabled={busy} onClick={() => run(() => api.start({
              coin_id: "monero", wallet_id: settings.active_wallet_id!, pool_id: settings.active_pool_id!, server_index: settings.active_server_index, profile: settings.profile,
            }))}>{t("btn.start")}</button>
          ) : (
            <button className="btn primary big" onClick={() => go("mining")}>Configurar mineração</button>
          )
        ) : (
          <>
            {snapshot!.state === "paused" ? (
              <button className="btn primary" disabled={busy} onClick={() => run(async () => {
                const left = await api.resume();
                if (left.length) throw `A mineração continua pausada por segurança: ${left.join(", ")}.`;
              })}>{t("btn.resume")}</button>
            ) : (
              <button className="btn" disabled={busy || !snapshot?.run} onClick={() => run(() => api.pause())}>{t("btn.pause")}</button>
            )}
            <button className="btn danger" disabled={busy} onClick={() => setConfirmStop(true)}>{t("btn.stop")}</button>
            <button className="btn" disabled={busy || !snapshot?.run} onClick={() => run(() => api.restart())}>{t("btn.restart")}</button>
          </>
        )}
      </div>
      {error && <Alert kind="err">{error}</Alert>}
      {confirmStop && (
        <Confirm title="Encerrar a mineração?" message="O minerador será fechado agora. Ele não será reiniciado automaticamente." confirmLabel="Encerrar" danger
          onCancel={() => setConfirmStop(false)} onConfirm={() => { setConfirmStop(false); run(() => api.stop()); }} />
      )}
    </div>
  );
}

export default function Dashboard() {
  const { snapshot: s, wallets, settings, advanced } = useApp();
  const [series, setSeries] = useState<{ t: string; h: number | null; cpu: number | null }[]>([]);
  const last = useRef<string>("");
  const [rewards, setRewards] = useState<any>(null);
  const [rewardsErr, setRewardsErr] = useState<string | null>(null);

  useEffect(() => {
    api.history(1).then((h) => setSeries(h.recent.slice(-200).map((x) => ({ t: new Date(x.ts).toLocaleTimeString("pt-BR"), h: x.hashrate, cpu: x.cpu_usage }))));
  }, []);
  useEffect(() => {
    if (!s || s.updated_at === last.current || s.state !== "mining") return;
    last.current = s.updated_at;
    setSeries((v) => [...v.slice(-300), { t: new Date(s.updated_at).toLocaleTimeString("pt-BR"), h: s.stats?.hashrate_10s ?? null, cpu: s.system?.cpu_usage_percent ?? null }]);
  }, [s?.updated_at]);

  const walletId = settings.active_wallet_id;
  const poolId = s?.run?.pool_id ?? settings.active_pool_id;
  useEffect(() => {
    if (!walletId || !poolId) return;
    const load = () => api.poolRewards(walletId, poolId).then((r) => (setRewards(r), setRewardsErr(null))).catch((e) => setRewardsErr(String(e)));
    load();
    const h = setInterval(load, 5 * 60 * 1000);
    return () => clearInterval(h);
  }, [walletId, poolId]);

  if (!s) return <p className="muted">Carregando…</p>;
  const st = s.stats;
  const sys = s.system;
  const gpu = sys?.gpus[0];
  const e = s.estimate;
  const wallet = wallets.find((w) => w.id === walletId);

  return (
    <div className="stack" style={{ gap: 14 }}>
      <div className="page-head">
        <div>
          <h1>{t("nav.dashboard")}</h1>
          <p className="subtitle">{s.computer_name} · atualizado {fmtDate(s.updated_at)}</p>
        </div>
        <StatusBadge state={s.state} label={s.state_label + (s.pause_reasons.length ? ` (${s.pause_reasons.map(reasonPt).join(", ")})` : "")} />
      </div>

      <Card>
        <div className="row between">
          <MiningControls />
          {s.run && (
            <div className="small muted" style={{ textAlign: "right" }}>
              Executando <b>{s.run.miner_name} {s.run.version}</b> (PID {s.run.pid})<br />
              {s.run.symbol} · {s.run.algorithm} · pool {s.run.pool_name} ({s.run.pool_url}{s.run.tls ? ", TLS" : ""})<br />
              Perfil {t(`profile.${s.run.profile}`)} · equipamento {s.run.worker} · carteira {s.run.wallet_masked}
            </div>
          )}
        </div>
      </Card>

      {s.last_error && <Alert kind="err">{s.last_error}</Alert>}
      {!s.thermal.sensor_available && s.run && <Alert kind="warn">{s.thermal.message}</Alert>}

      <div className="grid g4">
        <Stat label="Hashrate atual (10 s)" value={fmtHashrate(st?.hashrate_10s)} hint={`60 s: ${fmtHashrate(st?.hashrate_60s)} · 15 min: ${fmtHashrate(st?.hashrate_15m)}`} />
        <Stat label="Hashrate médio (sessão)" value={fmtHashrate(st?.hashrate_session_avg)} hint={`Máximo registrado: ${fmtHashrate(st?.hashrate_max)}`} />
        <Stat label="Shares aceitas / rejeitadas" value={`${st?.shares_accepted ?? 0} / ${st?.shares_rejected ?? 0}`} hint={`Taxa de rejeição: ${st?.reject_rate_percent != null ? fmtNum(st.reject_rate_percent, 2) + "%" : "—"}`} />
        <Stat label="Tempo minerando / na pool" value={fmtDuration(st?.miner_uptime_s)} hint={`Conectado à pool: ${fmtDuration(st?.pool_uptime_s)}${st?.ping_ms != null ? ` · ping ${st.ping_ms} ms` : ""}`} />
        <Stat label="Uso da CPU" value={`${fmtNum(sys?.cpu_usage_percent, 0)}%`} hint={`Threads do minerador: ${st?.threads ?? "—"}`} />
        <Stat label="Temperatura da CPU" value={fmtTemp(sys?.cpu_temperature.celsius)} hint={s.thermal.source ?? "sem sensor legível"} color={!sys?.cpu_temperature.celsius ? "var(--muted)" : undefined} />
        <Stat label="Memória em uso" value={sys ? `${fmtNum(sys.memory_used_mb / 1024, 1)} / ${fmtNum(sys.memory_total_mb / 1024, 1)} GB` : "—"} hint={st?.hugepages ? `Páginas grandes: ${st.hugepages[0]}/${st.hugepages[1]}` : undefined} />
        <Stat label="GPU" value={gpu ? `${fmtNum(gpu.usage_percent, 0)}% · ${fmtTemp(gpu.temperature_c)}` : "não monitorada"}
          hint={gpu?.power_w ? `Consumo: ${fmtNum(gpu.power_w, 0)} W (nvidia-smi)` : "Consumo energético: sem leitura confiável"} />
      </div>

      <Card title="Hashrate em tempo real">
        <div style={{ height: 220 }}>
          <ResponsiveContainer>
            <AreaChart data={series}>
              <defs><linearGradient id="hg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stopColor="#3b82f6" stopOpacity={0.5} /><stop offset="1" stopColor="#3b82f6" stopOpacity={0} /></linearGradient></defs>
              <CartesianGrid stroke="#263345" strokeDasharray="3 3" />
              <XAxis dataKey="t" stroke="#8b98a9" fontSize={11} minTickGap={40} />
              <YAxis stroke="#8b98a9" fontSize={11} tickFormatter={(v) => fmtHashrate(v)} width={80} />
              <Tooltip contentStyle={{ background: "#161e29", border: "1px solid #263345" }} formatter={(v: any) => fmtHashrate(v)} />
              <Area dataKey="h" name="Hashrate" stroke="#3b82f6" fill="url(#hg)" isAnimationActive={false} connectNulls />
            </AreaChart>
          </ResponsiveContainer>
        </div>
        {series.length === 0 && <p className="small muted">Sem dados ainda. O gráfico aparece quando a mineração estiver ativa.</p>}
      </Card>

      <div className="grid g2">
        <div className="card estimate">
          <div className="row between" style={{ marginBottom: 10 }}>
            <span className="tag est">{t("label.estimate")}</span>
            {e?.stale && <span className="tag red">dados desatualizados</span>}
          </div>
          {!e ? <p className="muted">A projeção aparece quando houver hashrate medido e dados de rede disponíveis.</p> : (
            <>
              <div className="grid g2">
                <div className="stat"><div className="label">Moeda/dia (após taxas)</div><div className="value">{fmtCoin(e.coin_per_day, e.symbol)}</div></div>
                <div className="stat"><div className="label">Valor/dia</div><div className="value">{fmtMoney(e.fiat_per_day, e.currency)}</div></div>
                <div className="stat"><div className="label">Energia/dia</div><div className="value">{e.energy_cost_day != null ? fmtMoney(e.energy_cost_day, e.currency) : "não informado"}</div></div>
                <div className="stat"><div className="label">Resultado/dia</div><div className="value" style={{ color: (e.result_day ?? 0) < 0 ? "var(--red)" : undefined }}>{fmtMoney(e.result_day, e.currency)}</div></div>
              </div>
              <p className="small muted">{e.note} Taxa da pool {e.pool_fee_percent ?? "?"}% + minerador {e.miner_fee_percent}%. Fontes: {e.network_source}; {e.price_source}. {fmtDate(e.data_updated_at)}</p>
            </>
          )}
        </div>
        <div className="card registered">
          <div className="row between" style={{ marginBottom: 10 }}>
            <span className="tag reg">{t("label.registered")}</span>
            <span className="small muted">{wallet ? wallet.name : "sem carteira ativa"}</span>
          </div>
          {rewardsErr && <p className="small warn-text">{rewardsErr}</p>}
          {!rewards && !rewardsErr && (
            <p className="muted">{walletId && poolId ? "Consultando a pool…" : "Escolha uma carteira e uma pool para ver o que a pool registrou."}</p>
          )}
          {rewards && (
            <>
              <div className="grid g2">
                <div className="stat"><div className="label">Saldo pendente na pool</div><div className="value">{fmtCoin(rewards.stats.amount_due)}</div></div>
                <div className="stat"><div className="label">Total já pago</div><div className="value">{fmtCoin(rewards.stats.amount_paid)}</div></div>
                <div className="stat"><div className="label">Hashrate visto pela pool</div><div className="value">{fmtHashrate(rewards.stats.pool_hashrate)}</div></div>
                <div className="stat"><div className="label">Último pagamento</div><div className="value" style={{ fontSize: 15 }}>{rewards.payments[0] ? `${fmtCoin(rewards.payments[0].amount)} em ${fmtDate(rewards.payments[0].ts)}` : "nenhum"}</div></div>
              </div>
              <p className="small muted">
                Pagamento mínimo: {rewards.stats.min_payout ?? "—"} XMR. Shares válidas/inválidas na pool: {rewards.stats.valid_shares ?? "—"} / {rewards.stats.invalid_shares ?? "—"}.
                Fonte: {rewards.stats.source}, {fmtDate(rewards.stats.fetched_at)}.
              </p>
            </>
          )}
        </div>
      </div>
      {advanced && s.thermal && <p className="small muted">Proteção térmica: {s.thermal.message} Reinícios automáticos nesta sessão: {s.auto_restarts}.</p>}
    </div>
  );
}

export function reasonPt(r: string) {
  return ({ user: "por você", remote: "pelo celular", thermal: "temperatura", battery: "bateria" } as any)[r] ?? r;
}
