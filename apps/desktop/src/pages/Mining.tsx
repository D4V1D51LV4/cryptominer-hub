import { useEffect, useState } from "react";
import { useApp } from "../context";
import { api, on } from "../services/api";
import type { MinerStatus, Profile } from "../services/types";
import { Alert, Card, Confirm, StatusBadge, useAction } from "../components/ui";
import { MinerInstallCard, ProfilePicker } from "../components/mining";
import { MiningControls } from "./Dashboard";
import { fmtDate, fmtHashrate } from "../lib/format";
import { t } from "../i18n";

function MinerManagement() {
  const [list, setList] = useState<MinerStatus[]>([]);
  const [upd, setUpd] = useState<string | null>(null);
  const [rm, setRm] = useState<{ id: string; v: string } | null>(null);
  const { busy, error, run } = useAction();
  const load = () => api.miners().then(setList);
  useEffect(() => void load(), []);
  return (
    <Card title="Mineradores instalados">
      {list.map((m) => (
        <div key={m.id} className="stack">
          <div className="row between">
            <div><b>{m.name}</b> <span className="small muted">({m.license}) · {m.dev_fee_note}</span></div>
            <div className="row">
              <button className="btn small" disabled={busy} onClick={() => run(async () => {
                const r = await api.minerCheckUpdate(m.id);
                setUpd(r.update_available ? `Nova versão oficial disponível: ${r.latest} (instalada: ${r.installed ?? "nenhuma"}).` : `Você já usa a versão mais recente (${r.latest}).`);
              })}>Verificar atualização</button>
              <button className="btn small" disabled={busy} onClick={() => run(async () => { const r = await api.minerUpdate(m.id); setUpd(`Atualizado para ${r.version}. ${r.verified_by.join(" · ")}`); await load(); })}>Atualizar</button>
              <button className="btn small" disabled={busy || m.installed.length < 2} onClick={() => run(async () => { const r = await api.minerRollback(m.id); setUpd(`Voltou para a versão ${r.version}.`); await load(); })}>Voltar versão anterior</button>
            </div>
          </div>
          {upd && <Alert kind="info">{upd}</Alert>}
          <table><thead><tr><th>Versão</th><th>Origem</th><th>SHA-256 do executável</th><th>Instalado</th><th /></tr></thead><tbody>
            {m.installed.map((i) => (
              <tr key={i.version}>
                <td>{i.version} {m.active?.version === i.version && <span className="tag reg">ativa</span>}</td>
                <td className="small" style={{ wordBreak: "break-all" }}>{i.source_url}</td>
                <td className="mono small" style={{ wordBreak: "break-all" }}>{i.executable_sha256}</td>
                <td className="small">{fmtDate(i.installed_at)}</td>
                <td><button className="btn small danger" onClick={() => setRm({ id: m.id, v: i.version })}>Remover</button></td>
              </tr>
            ))}
          </tbody></table>
          {m.installed.length === 0 && <MinerInstallCard minerId={m.id} onReady={load} />}
        </div>
      ))}
      {error && <Alert kind="err">{error}</Alert>}
      {rm && <Confirm title="Remover versão?" message={`Remover ${rm.id} ${rm.v} deste computador?`} confirmLabel="Remover" danger onCancel={() => setRm(null)}
        onConfirm={() => { const x = rm; setRm(null); run(async () => { await api.minerRemove(x.id, x.v); await load(); }); }} />}
    </Card>
  );
}

export default function MiningPage() {
  const { snapshot: s, wallets, catalog, settings, saveSettings, advanced, go } = useApp();
  const [walletId, setWalletId] = useState<number | null>(settings.active_wallet_id);
  const [poolId, setPoolId] = useState<string | null>(settings.active_pool_id);
  const [profile, setProfile] = useState<Profile>(settings.profile);
  const [logs, setLogs] = useState<string[]>([]);
  const [benchMsg, setBenchMsg] = useState<string | null>(null);
  const [bench, setBench] = useState<number | null>(null);
  const { busy, error, run } = useAction();
  const order = catalog?.coins.find((c) => c.id === "monero")?.pools ?? [];
  const rank = (id: string) => (order.indexOf(id) === -1 ? 999 : order.indexOf(id));
  const pools = (catalog?.pools.filter((p) => p.coin === "monero") ?? []).slice().sort((a, b) => rank(a.id) - rank(b.id));
  const running = !!s?.run;

  useEffect(() => {
    const un = on<string>("bench-progress", setBenchMsg);
    return () => void un.then((f) => f());
  }, []);
  useEffect(() => {
    if (!advanced) return;
    const load = () => api.logs(200).then(setLogs);
    load();
    const h = setInterval(load, 3000);
    return () => clearInterval(h);
  }, [advanced]);

  const save = () => run(() => saveSettings({ ...settings, active_wallet_id: walletId, active_pool_id: poolId, profile, active_server_index: poolId === settings.active_pool_id ? settings.active_server_index : 0 }));

  return (
    <div className="stack" style={{ gap: 14 }}>
      <div className="page-head">
        <div><h1>{t("nav.mining")}</h1><p className="subtitle">Configuração, controle e mineradores.</p></div>
        {s && <StatusBadge state={s.state} label={s.state_label} />}
      </div>
      <Card title="Configuração">
        <div className="grid g2">
          <label className="field">Carteira de recebimento
            <select value={walletId ?? ""} onChange={(e) => setWalletId(e.target.value ? Number(e.target.value) : null)} disabled={running}>
              <option value="">— escolha —</option>
              {wallets.filter((w) => w.coin === "monero").map((w) => <option key={w.id} value={w.id}>{w.name} ({w.address.slice(0, 8)}…)</option>)}
            </select>
          </label>
          <label className="field">Pool
            <select value={poolId ?? ""} onChange={(e) => setPoolId(e.target.value || null)} disabled={running}>
              <option value="">— escolha —</option>
              {pools.map((p) => <option key={p.id} value={p.id}>{p.name}{p.fee_percent != null ? ` (taxa ${p.fee_percent}%)` : ""}</option>)}
            </select>
          </label>
        </div>
        {wallets.length === 0 && <p className="small"><a href="#" onClick={() => go("wallets")}>Cadastre uma carteira</a> antes de minerar.</p>}
        <div style={{ marginTop: 12 }}><ProfilePicker value={profile} onChange={setProfile} allowCustom={advanced} /></div>
        {profile === "personalizado" && <p className="small muted">Ajuste threads e prioridade em Configurações → Perfil personalizado.</p>}
        <div className="row" style={{ marginTop: 12 }}>
          <button className="btn" disabled={busy || running} onClick={save}>{t("btn.save")}</button>
          {running && <span className="small muted">Encerre a mineração para trocar carteira, pool ou perfil.</span>}
        </div>
      </Card>
      <Card title="Controle"><MiningControls /></Card>
      <Card title="Medir desempenho (benchmark offline, sem pool)">
        <div className="row">
          <button className="btn" disabled={busy || running} onClick={() => run(async () => setBench((await api.benchmark(profile)).hashrate))}>{busy ? "Medindo…" : `Medir com perfil ${t(`profile.${profile}`)}`}</button>
          {bench && <span>Resultado: <b>{fmtHashrate(bench)}</b></span>}
          {busy && benchMsg && <span className="small muted">{benchMsg}</span>}
        </div>
      </Card>
      {error && <Alert kind="err">{error}</Alert>}
      <MinerManagement />
      {advanced && (
        <Card title="Saída do minerador (registro)">
          <div className="logbox mono">{logs.join("\n") || "Sem registros ainda."}</div>
        </Card>
      )}
    </div>
  );
}
