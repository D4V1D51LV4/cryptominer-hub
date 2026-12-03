import { useState } from "react";
import { useApp } from "../context";
import { api } from "../services/api";
import { Alert, Card, Confirm, useAction } from "../components/ui";
import { PoolCard } from "../components/mining";
import { t } from "../i18n";

export default function PoolsPage() {
  const { catalog, reloadCatalog, settings, saveSettings, advanced } = useApp();
  const [sel, setSel] = useState<string | null>(settings.active_pool_id);
  const [server, setServer] = useState(settings.active_server_index);
  const [form, setForm] = useState({ name: "", host: "", port: "3333", tls: false, backup_host: "", backup_port: "", fee_percent: "", min_payout: "", website: "", kind: "pool" });
  const [del, setDel] = useState<string | null>(null);
  const { busy, error, run } = useAction();
  const order = catalog?.coins.find((c) => c.id === "monero")?.pools ?? [];
  const rank = (id: string) => (order.indexOf(id) === -1 ? 999 : order.indexOf(id));
  const pools = (catalog?.pools.filter((p) => p.coin === "monero") ?? []).slice().sort((a, b) => rank(a.id) - rank(b.id));
  return (
    <div className="stack" style={{ gap: 14 }}>
      <div className="page-head">
        <div><h1>{t("nav.pools")}</h1><p className="subtitle">Pools são serviços de terceiros; regras, taxas e disponibilidade podem mudar.</p></div>
        <button className="btn primary" disabled={!sel} onClick={() => run(() => saveSettings({ ...settings, active_pool_id: sel, active_server_index: server }))}>Usar pool selecionada</button>
      </div>
      <Card title="Comparativo">
        <table>
          <thead><tr><th>Pool</th><th>Tipo</th><th>Taxa</th><th>Pagamento mín.</th><th>Método</th><th>Consulta de ganhos</th></tr></thead>
          <tbody>
            {pools.map((p) => (
              <tr key={p.id}>
                <td>{p.name} {settings.active_pool_id === p.id && <span className="tag blue">em uso</span>}</td>
                <td>{p.kind === "pool" ? "Pool" : p.kind === "p2pool" ? "P2Pool (nó próprio)" : "Solo (nó próprio)"}</td>
                <td>{p.fee_percent === null ? "consulte" : `${p.fee_percent}%`}</td>
                <td>{p.min_payout ?? "consulte"}</td>
                <td className="small">{p.payout_scheme}</td>
                <td className="small">{p.api ? "automática" : "pelo site"}</td>
              </tr>
            ))}
          </tbody>
        </table>
        <p className="small muted">Para iniciantes: pools com taxa baixa e pagamento mínimo baixo recebem pagamentos mais cedo. P2Pool e Solo exigem um nó Monero completo instalado por você.</p>
      </Card>
      <div className="stack">
        {pools.map((p) => (
          <div key={p.id}>
            <PoolCard pool={p} selected={sel === p.id} onSelect={() => { setSel(p.id); setServer(0); }} serverIndex={sel === p.id ? server : 0} onServer={setServer} />
            {p.custom && <button className="btn small danger" style={{ marginTop: 6 }} onClick={() => setDel(p.id)}>Remover pool</button>}
          </div>
        ))}
      </div>
      <Card title="Cadastrar pool manualmente">
        <div className="grid g3">
          <label className="field">Nome<input value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} /></label>
          <label className="field">Servidor<input value={form.host} onChange={(e) => setForm({ ...form, host: e.target.value })} placeholder="pool.exemplo.com" /></label>
          <label className="field">Porta<input type="number" value={form.port} onChange={(e) => setForm({ ...form, port: e.target.value })} /></label>
          <label className="field">Servidor alternativo<input value={form.backup_host} onChange={(e) => setForm({ ...form, backup_host: e.target.value })} /></label>
          <label className="field">Porta alternativa<input type="number" value={form.backup_port} onChange={(e) => setForm({ ...form, backup_port: e.target.value })} /></label>
          <label className="field">Taxa (%)<input type="number" value={form.fee_percent} onChange={(e) => setForm({ ...form, fee_percent: e.target.value })} /></label>
          <label className="field">Pagamento mínimo (XMR)<input type="number" value={form.min_payout} onChange={(e) => setForm({ ...form, min_payout: e.target.value })} /></label>
          <label className="field">Site<input value={form.website} onChange={(e) => setForm({ ...form, website: e.target.value })} placeholder="https://" /></label>
          {advanced && (
            <label className="field">Tipo<select value={form.kind} onChange={(e) => setForm({ ...form, kind: e.target.value })}><option value="pool">Pool</option><option value="p2pool">P2Pool</option><option value="solo">Solo (monerod)</option></select></label>
          )}
        </div>
        <label className="row" style={{ marginTop: 10 }}><input type="checkbox" checked={form.tls} onChange={(e) => setForm({ ...form, tls: e.target.checked })} /> Conexão criptografada (TLS)</label>
        <p className="small muted">A senha/identificação do worker usada é o nome do equipamento definido em Configurações.</p>
        {error && <Alert kind="err">{error}</Alert>}
        <button className="btn primary" disabled={busy || !form.name || !form.host} style={{ marginTop: 10 }} onClick={() => run(async () => {
          const p = await api.poolAddCustom({
            name: form.name, coin_id: "monero", host: form.host, port: Number(form.port), tls: form.tls,
            backup_host: form.backup_host || null, backup_port: form.backup_port ? Number(form.backup_port) : null,
            fee_percent: form.fee_percent ? Number(form.fee_percent) : null, min_payout: form.min_payout ? Number(form.min_payout) : null,
            website: form.website || null, kind: form.kind,
          });
          reloadCatalog();
          setSel(p.id);
        })}>Cadastrar</button>
      </Card>
      {del && <Confirm title="Remover pool?" message="A pool cadastrada por você será removida." confirmLabel="Remover" danger onCancel={() => setDel(null)}
        onConfirm={() => { const id = del; setDel(null); run(async () => { await api.poolDeleteCustom(id); reloadCatalog(); }); }} />}
    </div>
  );
}
