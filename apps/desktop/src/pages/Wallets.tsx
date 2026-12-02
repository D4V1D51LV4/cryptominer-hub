import { useState } from "react";
import { useApp } from "../context";
import { api } from "../services/api";
import { Alert, Card, Confirm, useAction } from "../components/ui";
import { WalletForm } from "../components/mining";
import { fmtDate } from "../lib/format";
import { t } from "../i18n";

export default function WalletsPage() {
  const { wallets, reloadWallets, settings, saveSettings, catalog } = useApp();
  const [del, setDel] = useState<number | null>(null);
  const [edit, setEdit] = useState<{ id: number; name: string } | null>(null);
  const [coin, setCoin] = useState("monero");
  const { error, run } = useAction();
  const mineable = catalog?.coins.filter((c) => c.status === "enabled") ?? [];
  return (
    <div className="stack" style={{ gap: 14 }}>
      <div className="page-head"><div><h1>{t("nav.wallets")}</h1><p className="subtitle">Endereços públicos onde as recompensas são depositadas pela pool.</p></div></div>
      <Alert kind="info">
        O CryptoMiner Hub não cria carteiras, não guarda fundos e nunca pede frase-semente ou chave privada. Se alguém pedir essas informações, é golpe.
      </Alert>
      {error && <Alert kind="err">{error}</Alert>}
      <Card title="Carteiras cadastradas">
        {wallets.length === 0 && <p className="muted">Nenhuma carteira ainda.</p>}
        <table><tbody>
          {wallets.map((w) => (
            <tr key={w.id}>
              <td>
                {edit?.id === w.id ? (
                  <input value={edit.name} onChange={(e) => setEdit({ ...edit, name: e.target.value })} />
                ) : <b>{w.name}</b>} {settings.active_wallet_id === w.id && <span className="tag blue">em uso</span>}
                <div className="mono small muted" style={{ wordBreak: "break-all" }}>{w.address}</div>
                <div className="small muted">{w.coin.toUpperCase()} · rede {w.network} · desde {fmtDate(w.created_at)}</div>
              </td>
              <td style={{ whiteSpace: "nowrap", textAlign: "right" }}>
                {edit?.id === w.id ? (
                  <button className="btn small primary" onClick={() => run(async () => { await api.walletRename(w.id, edit.name); setEdit(null); await reloadWallets(); })}>Salvar</button>
                ) : <button className="btn small" onClick={() => setEdit({ id: w.id, name: w.name })}>Renomear</button>}{" "}
                <button className="btn small" onClick={() => run(() => saveSettings({ ...settings, active_wallet_id: w.id }))}>Usar</button>{" "}
                <button className="btn small danger" onClick={() => setDel(w.id)}>Excluir</button>
              </td>
            </tr>
          ))}
        </tbody></table>
      </Card>
      <Card title="Adicionar carteira">
        <label className="field" style={{ marginBottom: 10 }}>Moeda
          <select value={coin} onChange={(e) => setCoin(e.target.value)}>{mineable.map((c) => <option key={c.id} value={c.id}>{c.name} ({c.symbol})</option>)}</select>
        </label>
        <WalletForm coinId={coin} onSaved={() => {}} />
      </Card>
      {del !== null && <Confirm title="Excluir carteira?" message="O endereço será removido do aplicativo (seus fundos não são afetados)." confirmLabel="Excluir" danger
        onCancel={() => setDel(null)} onConfirm={() => { const id = del; setDel(null); run(async () => { await api.walletDelete(id); await reloadWallets(); }); }} />}
    </div>
  );
}
