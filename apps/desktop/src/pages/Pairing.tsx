import { useEffect, useState } from "react";
import QRCode from "qrcode";
import { api } from "../services/api";
import type { PairingTicket } from "../services/types";
import { Alert, Card, Confirm, useAction, useLoad } from "../components/ui";
import { fmtDate } from "../lib/format";
import { t } from "../i18n";

export default function PairingPage() {
  const status = useLoad(() => api.remoteStatus(), []);
  const devices = useLoad(() => api.devices(), []);
  const [ticket, setTicket] = useState<PairingTicket | null>(null);
  const [qr, setQr] = useState<string | null>(null);
  const [left, setLeft] = useState(0);
  const [rev, setRev] = useState<string | null>(null);
  const { busy, error, run } = useAction();
  const st = status.data;

  useEffect(() => {
    if (!ticket) return;
    QRCode.toDataURL(ticket.qr_payload, { width: 280, margin: 1, errorCorrectionLevel: "M" }).then(setQr);
    const tick = () => {
      const s = Math.max(0, Math.round((new Date(ticket.expires_at).getTime() - Date.now()) / 1000));
      setLeft(s);
      if (s === 0) { setTicket(null); setQr(null); }
      devices.reload();
    };
    tick();
    const h = setInterval(tick, 3000);
    return () => clearInterval(h);
  }, [ticket]);

  return (
    <div className="stack" style={{ gap: 14 }}>
      <div className="page-head"><div><h1>{t("nav.pairing")}</h1><p className="subtitle">Controle a mineração pelo CryptoMiner Hub Mobile (Android) na mesma rede Wi-Fi.</p></div></div>
      {error && <Alert kind="err">{error}</Alert>}
      <Card title="1. Acesso pela rede local">
        <div className="row between">
          <div>
            {st?.running ? <span className="tag reg">ativo na porta {st.port}</span> : <span className="tag muted">desativado</span>}
            <p className="small muted" style={{ marginBottom: 0 }}>
              O serviço só escuta na rede local, com criptografia (TLS) e exige pareamento. Nenhuma porta é aberta no roteador e o UPnP não é usado.
              Na primeira ativação o Windows pode perguntar se permite o acesso na rede privada — a decisão é sua.
            </p>
          </div>
          <button className={`btn ${st?.running ? "danger" : "primary"}`} disabled={busy} onClick={() => run(async () => { await api.remoteEnable(!st?.running); setTicket(null); status.reload(); })}>
            {st?.running ? "Desativar" : "Ativar acesso pelo celular"}
          </button>
        </div>
        {st?.running && <p className="small muted">Endereços deste computador: {st.hosts.join(", ") || "nenhuma rede local"} · impressão digital do certificado: <span className="mono">{st.fingerprint?.slice(0, 32)}…</span></p>}
        <p className="small muted">Para acessar fora de casa, use uma VPN própria (ex.: WireGuard/Tailscale) em vez de expor o computador à internet.</p>
      </Card>
      {st?.running && (
        <Card title="2. Mostrar QR Code">
          {!ticket ? (
            <button className="btn primary" disabled={busy} onClick={() => run(async () => setTicket(await api.pairingStart()))}>Gerar QR Code de pareamento</button>
          ) : (
            <div className="row" style={{ alignItems: "flex-start", gap: 24 }}>
              {qr && <div className="qr"><img src={qr} width={280} height={280} alt="QR Code de pareamento" /></div>}
              <div className="stack">
                <ol>
                  <li>Abra o <b>CryptoMiner Hub Mobile</b> no celular.</li>
                  <li>Toque em <b>Parear computador</b> e aponte a câmera para o QR Code.</li>
                  <li>Confira se o celular mostra o código <b style={{ fontSize: 20, letterSpacing: 3 }}>{ticket.short_code}</b>.</li>
                  <li>Uma janela aparecerá aqui pedindo sua autorização.</li>
                </ol>
                <div className="small muted">O código vale por {Math.floor(left / 60)}:{String(left % 60).padStart(2, "0")} e só pode ser usado uma vez.</div>
                <button className="btn" onClick={() => { api.pairingCancel(); setTicket(null); setQr(null); }}>Cancelar</button>
              </div>
            </div>
          )}
        </Card>
      )}
      <Card title="Smartphones autorizados">
        <table><thead><tr><th>Aparelho</th><th>Pareado em</th><th>Último acesso</th><th>Situação</th><th /></tr></thead><tbody>
          {devices.data?.map((d) => (
            <tr key={d.id}>
              <td>{d.name}</td><td className="small">{fmtDate(d.created_at)}</td><td className="small">{fmtDate(d.last_seen_at)}</td>
              <td>{d.revoked_at ? <span className="tag red">revogado</span> : <span className="tag reg">autorizado</span>}</td>
              <td>{!d.revoked_at && <button className="btn small danger" onClick={() => setRev(d.id)}>Revogar</button>}</td>
            </tr>
          ))}
        </tbody></table>
        {!devices.data?.length && <p className="muted">Nenhum aparelho pareado.</p>}
      </Card>
      {rev && <Confirm title="Revogar smartphone?" message="O aparelho perde o acesso imediatamente e precisará ser pareado de novo." confirmLabel="Revogar" danger
        onCancel={() => setRev(null)} onConfirm={() => { const id = rev; setRev(null); run(async () => { await api.deviceRevoke(id); devices.reload(); }); }} />}
    </div>
  );
}
