// Componentes reutilizados pelo assistente e pelas telas.
import { useEffect, useState } from "react";
import { api, errMsg, on } from "../services/api";
import type { AddressCheck, CalcResult, MarketSnapshot, MinerStatus, Pool, Profile } from "../services/types";
import { Alert, useAction } from "./ui";
import { fmtCoin, fmtDate, fmtHashrate, fmtMoney } from "../lib/format";
import { t } from "../i18n";
import { useApp } from "../context";

export const PROFILE_INFO: Record<Profile, { desc: string; threads: string }> = {
  economico: { desc: "Usa cerca de 1/4 das threads com prioridade baixa. Menos calor, menos consumo, computador continua leve.", threads: "≈25% das threads" },
  equilibrado: { desc: "Usa cerca de metade das threads. Bom equilíbrio entre desempenho, temperatura e uso do computador.", threads: "≈50% das threads" },
  desempenho: { desc: "Usa cerca de 3/4 das threads, sempre deixando folga para o sistema. Mais calor e consumo.", threads: "≈75% das threads" },
  personalizado: { desc: "Você define threads, prioridade e outros parâmetros (modo avançado).", threads: "definido por você" },
};

export function ProfilePicker(props: { value: Profile; onChange: (p: Profile) => void; allowCustom?: boolean }) {
  const list: Profile[] = props.allowCustom ? ["economico", "equilibrado", "desempenho", "personalizado"] : ["economico", "equilibrado", "desempenho"];
  return (
    <div className="grid g3">
      {list.map((p) => (
        <button key={p} className={`choice ${props.value === p ? "selected" : ""}`} onClick={() => props.onChange(p)}>
          <div style={{ fontWeight: 600, marginBottom: 4 }}>{t(`profile.${p}`)}</div>
          <div className="small muted">{PROFILE_INFO[p].threads}</div>
          <div className="small" style={{ marginTop: 6 }}>{PROFILE_INFO[p].desc}</div>
        </button>
      ))}
    </div>
  );
}

export function WalletForm(props: { coinId: string; onSaved: (id: number) => void }) {
  const { reloadWallets } = useApp();
  const [name, setName] = useState("Minha carteira principal");
  const [addr, setAddr] = useState("");
  const [chk, setChk] = useState<AddressCheck | null>(null);
  const { busy, error, run } = useAction();
  useEffect(() => {
    if (addr.trim().length < 10) return setChk(null);
    const h = setTimeout(() => api.validateAddress(props.coinId, addr).then(setChk).catch(() => setChk(null)), 250);
    return () => clearTimeout(h);
  }, [addr, props.coinId]);
  return (
    <div className="stack">
      <label className="field">
        Nome da carteira
        <input value={name} onChange={(e) => setName(e.target.value)} maxLength={60} />
      </label>
      <label className="field">
        Endereço PÚBLICO de recebimento
        <textarea rows={2} value={addr} onChange={(e) => setAddr(e.target.value.replace(/\s/g, ""))} placeholder="Cole aqui o endereço (começa com 4 ou 8)" spellCheck={false} className="mono" />
      </label>
      {chk && <Alert kind={chk.valid ? "ok" : "err"}>{chk.message}</Alert>}
      {chk?.warnings.map((w) => <Alert key={w} kind="warn">{w}</Alert>)}
      <Alert kind="info">
        Nunca informe frase-semente (as 25 palavras) ou chave privada. O aplicativo só precisa do endereço público, como um "número de conta" para receber.
        Um endereço errado ou de outra rede faz as recompensas serem perdidas.
      </Alert>
      {error && <Alert kind="err">{error}</Alert>}
      <div>
        <button className="btn primary" disabled={!chk?.valid || busy} onClick={() => run(async () => {
          const w = await api.walletAdd(name, props.coinId, addr);
          await reloadWallets();
          props.onSaved(w.id);
        })}>Salvar carteira</button>
      </div>
    </div>
  );
}

export function PoolCard(props: { pool: Pool; selected?: boolean; onSelect?: () => void; serverIndex?: number; onServer?: (i: number) => void }) {
  const p = props.pool;
  const [test, setTest] = useState<string | null>(null);
  const idx = props.serverIndex ?? 0;
  const s = p.servers[idx];
  return (
    <div className={`choice ${props.selected ? "selected" : ""}`} onClick={props.onSelect}>
      <div className="row between">
        <div style={{ fontWeight: 600 }}>{props.selected ? "✓ " : ""}{p.name} {props.selected && <span className="tag blue">selecionada</span>} {p.custom && <span className="tag muted">sua</span>} {p.kind !== "pool" && <span className="tag red">avançado</span>}</div>
        <div className="small muted">Taxa: {p.fee_percent === null ? "consulte o site" : `${p.fee_percent}%`} · Pagamento mín.: {p.min_payout ?? "consulte"} {p.min_payout !== null ? "XMR" : ""}</div>
      </div>
      <div className="small" style={{ margin: "6px 0" }}>{p.beginner_summary}</div>
      <div className="small muted">Pagamento: {p.payout_scheme} · Dados conferidos em {p.verified_at}{p.website && <> · <a href={p.website} target="_blank" rel="noreferrer" onClick={(e) => e.stopPropagation()}>site</a></>}</div>
      {props.selected && (
        <div className="row" style={{ marginTop: 10 }} onClick={(e) => e.stopPropagation()}>
          <select value={idx} onChange={(e) => props.onServer?.(Number(e.target.value))}>
            {p.servers.map((sv, i) => (
              <option key={i} value={i}>{sv.host}:{sv.port} {sv.tls ? "(TLS)" : ""} — {sv.description}</option>
            ))}
          </select>
          <button className="btn small" onClick={async () => {
            setTest("testando…");
            try { setTest(`conectou em ${await api.poolTest(s.host, s.port)} ms`); } catch (e) { setTest(errMsg(e)); }
          }}>Testar conexão</button>
          {test && <span className="small muted">{test}</span>}
        </div>
      )}
      {props.selected && p.notes.map((n) => <div key={n} className="small warn-text" style={{ marginTop: 6 }}>• {n}</div>)}
    </div>
  );
}

export function MinerInstallCard(props: { minerId?: string; onReady?: () => void }) {
  const id = props.minerId ?? "xmrig";
  const [st, setSt] = useState<MinerStatus | null>(null);
  const [prog, setProg] = useState<{ done: number; total: number | null } | null>(null);
  const { busy, error, run } = useAction();
  const load = () => api.miners().then((l) => setSt(l.find((m) => m.id === id) ?? null));
  useEffect(() => {
    load();
    const un = on<any>("install-progress", (p) => p.id === id && setProg({ done: p.done, total: p.total }));
    return () => void un.then((f) => f());
  }, [id]);
  if (!st) return null;
  return (
    <div className="card">
      <div className="row between">
        <div>
          <b>{st.name}</b> <span className="small muted">licença {st.license} · {st.website}</span>
          <div className="small muted">Fonte oficial: github.com/xmrig/xmrig · {st.dev_fee_note}</div>
        </div>
        {st.active ? <span className="tag reg">instalado {st.active.version}</span> : <span className="tag muted">não instalado</span>}
      </div>
      {st.active && (
        <div className="small muted" style={{ marginTop: 8 }}>
          Verificação: {st.active.verified_by.join(" · ")}
        </div>
      )}
      {!st.active && (
        <div className="stack" style={{ marginTop: 10 }}>
          <div className="small">
            O minerador será baixado do repositório oficial (versão {st.pinned_version}) e só será usado se o código SHA-256 conferir com o registrado no aplicativo.
            Nada é executado durante a instalação.
          </div>
          {prog && busy && (
            <div className="progress"><div style={{ width: `${prog.total ? (prog.done / prog.total) * 100 : 50}%` }} /></div>
          )}
          <div>
            <button className="btn primary" disabled={busy || !st.platform_supported} onClick={() => run(async () => { await api.minerInstall(id); await load(); props.onReady?.(); })}>
              {busy ? "Baixando e verificando…" : "Instalar minerador oficial"}
            </button>
          </div>
        </div>
      )}
      {error && <div style={{ marginTop: 10 }}><Alert kind="err">{error}</Alert></div>}
    </div>
  );
}

/** Estimativa a partir de hashrate + dados de rede/cotação reais. */
export function useEstimate(hashrate: number | null, poolFee: number | null, currency: string, watts: number | null, tariff: number | null, hours = 24) {
  const [market, setMarket] = useState<MarketSnapshot | null>(null);
  const [res, setRes] = useState<CalcResult | null>(null);
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => {
    api.market(false).then(setMarket).catch((e) => setErr(errMsg(e)));
  }, []);
  useEffect(() => {
    if (!market?.network || !hashrate) return setRes(null);
    const price = market.price ? (currency === "USD" ? market.price.value.usd : currency === "EUR" ? market.price.value.eur : market.price.value.brl) : null;
    api
      .calculate({
        hashrate_hs: hashrate,
        network_difficulty: market.network.value.difficulty,
        block_reward: market.network.value.block_reward,
        coin_price: price ?? null,
        pool_fee_percent: poolFee ?? 0,
        miner_fee_percent: 1,
        other_costs_per_day: 0,
        watts: watts ?? 0,
        tariff_per_kwh: tariff ?? 0,
        hours_per_day: hours,
        hardware_cost: null,
      })
      .then((r) => (setRes(r), setErr(null)))
      .catch((e) => setErr(errMsg(e)));
  }, [market, hashrate, poolFee, currency, watts, tariff, hours]);
  return { market, res, err };
}

export function SourceLine({ market }: { market: MarketSnapshot | null }) {
  if (!market) return null;
  return (
    <div className="small muted">
      {market.network && <>Rede: {market.network.source}, atualizado {fmtDate(market.network.fetched_at)}{market.network.stale && <b className="warn-text"> (desatualizado)</b>}. </>}
      {market.price && <>Cotação: {market.price.source}, {fmtDate(market.price.fetched_at)}{market.price.stale && <b className="warn-text"> (desatualizada)</b>}.</>}
      {!market.network && <span className="err-text">Dados da rede indisponíveis: a estimativa não pôde ser atualizada. </span>}
      {market.errors.length > 0 && <span className="warn-text"> Falhas: {market.errors.join("; ")}</span>}
    </div>
  );
}

export function EstimateSummary(props: { hashrate: number | null; res: CalcResult | null; currency: string; market: MarketSnapshot | null; hashrateSource: string }) {
  const { res } = props;
  return (
    <div className="card estimate">
      <div className="row between" style={{ marginBottom: 10 }}>
        <span className="tag est">{t("label.estimate")}</span>
        <span className="small muted">Hashrate usado: {fmtHashrate(props.hashrate)} ({props.hashrateSource})</span>
      </div>
      {!res ? (
        <div className="muted">Sem dados suficientes para estimar.</div>
      ) : (
        <div className="grid g4">
          <div className="stat"><div className="label">Moeda/dia (após taxas)</div><div className="value">{fmtCoin(res.coin_per_day_net_of_fees)}</div></div>
          <div className="stat"><div className="label">Receita bruta/dia</div><div className="value">{fmtMoney(res.revenue_gross_day, props.currency)}</div></div>
          <div className="stat"><div className="label">Energia/dia</div><div className="value">{fmtMoney(res.energy_cost_day, props.currency)}</div></div>
          <div className="stat"><div className="label">Resultado em 30 dias</div><div className="value" style={{ color: (res.result_30d ?? 0) < 0 ? "var(--red)" : "var(--green)" }}>{fmtMoney(res.result_30d, props.currency)}</div></div>
        </div>
      )}
      {res && <div className="small muted" style={{ marginTop: 8 }}>{res.notes.join(" ")}</div>}
      <SourceLine market={props.market} />
    </div>
  );
}
