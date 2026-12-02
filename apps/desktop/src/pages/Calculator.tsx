import { useEffect, useState } from "react";
import { useApp } from "../context";
import { api, errMsg } from "../services/api";
import type { CalcResult, MarketSnapshot } from "../services/types";
import { Alert, Card } from "../components/ui";
import { SourceLine } from "../components/mining";
import { fmtCoin, fmtMoney, fmtNum } from "../lib/format";
import { t } from "../i18n";

export default function CalculatorPage() {
  const { settings, saveSettings, snapshot, catalog } = useApp();
  const [market, setMarket] = useState<MarketSnapshot | null>(null);
  const [cur, setCur] = useState(settings.energy.currency);
  const [f, setF] = useState({
    country: settings.energy.country, hashrate: "", watts: settings.energy.watts?.toString() ?? "", tariff: settings.energy.tariff_per_kwh?.toString() ?? "",
    hours: settings.energy.hours_per_day.toString(), poolFee: "", minerFee: "1", other: "0", hw: "",
  });
  const [res, setRes] = useState<CalcResult | null>(null);
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    api.market(false).then(setMarket).catch((e) => setErr(errMsg(e)));
    api.latestBenchmark().then((b) => {
      const live = snapshot?.stats?.hashrate_session_avg ?? snapshot?.stats?.hashrate_60s;
      const h = live || b?.hashrate;
      if (h) setF((x) => ({ ...x, hashrate: x.hashrate || h.toFixed(0) }));
    });
    const p = catalog?.pools.find((p) => p.id === settings.active_pool_id);
    if (p?.fee_percent != null) setF((x) => ({ ...x, poolFee: x.poolFee || String(p.fee_percent) }));
  }, []);

  const price = market?.price ? (cur === "USD" ? market.price.value.usd : cur === "EUR" ? market.price.value.eur : market.price.value.brl) : null;

  useEffect(() => {
    if (!market?.network) return;
    const n = (s: string) => (s.trim() === "" ? 0 : Number(s.replace(",", ".")));
    api.calculate({
      hashrate_hs: n(f.hashrate), network_difficulty: market.network.value.difficulty, block_reward: market.network.value.block_reward,
      coin_price: price ?? null, pool_fee_percent: n(f.poolFee), miner_fee_percent: n(f.minerFee), other_costs_per_day: n(f.other),
      watts: n(f.watts), tariff_per_kwh: n(f.tariff), hours_per_day: n(f.hours), hardware_cost: f.hw ? n(f.hw) : null,
    }).then((r) => (setRes(r), setErr(null))).catch((e) => (setRes(null), setErr(errMsg(e))));
  }, [f, market, cur]);

  const field = (k: keyof typeof f, label: string, hint?: string) => (
    <label className="field">{label}<input value={f[k]} onChange={(e) => setF({ ...f, [k]: e.target.value })} inputMode="decimal" />{hint && <span className="small">{hint}</span>}</label>
  );
  const coin = (v: number | null | undefined) => (v != null && price ? v / price : null);

  return (
    <div className="stack" style={{ gap: 14 }}>
      <div className="page-head">
        <div><h1>{t("nav.calculator")}</h1><p className="subtitle">Simulação financeira. Nenhum resultado é garantido.</p></div>
        <div className="row">
          <select value={cur} onChange={(e) => setCur(e.target.value)}><option>BRL</option><option>USD</option><option>EUR</option></select>
          <button className="btn" onClick={() => api.market(true).then(setMarket).catch((e) => setErr(errMsg(e)))}>Atualizar dados</button>
          <button className="btn" onClick={() => saveSettings({ ...settings, energy: { ...settings.energy, country: f.country, currency: cur, watts: f.watts ? Number(f.watts) : null, tariff_per_kwh: f.tariff ? Number(f.tariff) : null, hours_per_day: Number(f.hours) || 24 } })}>Salvar como padrão</button>
        </div>
      </div>
      <SourceLine market={market} />
      <div className="grid g2">
        <Card title="Seus dados">
          <div className="grid g2">
            <label className="field">País<select value={f.country} onChange={(e) => setF({ ...f, country: e.target.value })}><option value="BR">Brasil</option><option value="PT">Portugal</option><option value="US">Estados Unidos</option><option value="OUTRO">Outro</option></select></label>
            {field("hashrate", "Hashrate (H/s)", "Preenchido com a sua medição/mineração quando disponível")}
            {field("watts", "Consumo do equipamento (W)")}
            {field("tariff", `Tarifa de energia (${cur}/kWh)`, "Veja na conta de luz (com impostos)")}
            {field("hours", "Horas minerando por dia")}
            {field("poolFee", "Taxa da pool (%)")}
            {field("minerFee", "Taxa do minerador (%)", "XMRig oficial: 1%")}
            {field("other", `Outros custos por dia (${cur})`)}
            {field("hw", `Investimento em equipamento (${cur}, opcional)`)}
          </div>
          <p className="small muted">Cotação usada: {fmtMoney(price, cur)} por XMR.</p>
        </Card>
        <div className="card estimate">
          <span className="tag est">{t("label.estimate")}</span>
          {err && <div style={{ marginTop: 10 }}><Alert kind="err">{err}</Alert></div>}
          {res && (
            <table style={{ marginTop: 10 }}><tbody>
              <tr><th>Moeda minerada por dia (bruto)</th><td>{fmtCoin(res.coin_per_day_gross)}</td></tr>
              <tr><th>1. Receita bruta estimada / dia</th><td>{fmtMoney(res.revenue_gross_day, cur)}</td></tr>
              <tr><th>2. Taxas da pool / dia</th><td>{fmtMoney(res.pool_fees_day, cur)}</td></tr>
              <tr><th>Taxa do minerador / dia</th><td>{fmtMoney(res.miner_fees_day, cur)}</td></tr>
              <tr><th>3. Custos de operação / dia</th><td>{fmtMoney(res.operating_costs_day, cur)}</td></tr>
              <tr><th>4. Custo de energia / dia</th><td>{fmtMoney(res.energy_cost_day, cur)} <span className="small muted">({fmtNum(res.energy_kwh_day, 2)} kWh)</span></td></tr>
              <tr><th>5. Custo de energia / semana</th><td>{fmtMoney(res.energy_cost_week, cur)}</td></tr>
              <tr><th>6. Custo de energia / mês</th><td>{fmtMoney(res.energy_cost_month, cur)}</td></tr>
              <tr><th>Receita líquida / dia</th><td>{fmtMoney(res.net_revenue_day, cur)}</td></tr>
              <tr><th>7. Resultado líquido / dia</th><td style={{ color: (res.result_day ?? 0) < 0 ? "var(--red)" : "var(--green)" }}>{fmtMoney(res.result_day, cur)} <span className="small muted">({fmtCoin(coin(res.result_day))})</span></td></tr>
              <tr><th>8. Projeção 30 dias</th><td>{fmtMoney(res.result_30d, cur)}</td></tr>
              <tr><th>9. Projeção 90 dias</th><td>{fmtMoney(res.result_90d, cur)}</td></tr>
              <tr><th>10. Ponto de equilíbrio</th><td className="small">
                tarifa máx. {fmtMoney(res.breakeven_tariff, cur)}/kWh · cotação mín. {fmtMoney(res.breakeven_coin_price, cur)}/XMR
                {res.payback_days != null && <> · retorno do investimento em {fmtNum(res.payback_days, 0)} dias</>}
              </td></tr>
            </tbody></table>
          )}
          {res && <p className="small muted">{res.notes.join(" ")}</p>}
          {market?.price && (
            <p className="small muted">
              Conversões do resultado diário: {fmtMoney(res?.result_day != null && price ? (res.result_day / price) * (market.price.value.brl ?? 0) : null, "BRL")} ·{" "}
              {fmtMoney(res?.result_day != null && price ? (res.result_day / price) * (market.price.value.usd ?? 0) : null, "USD")} ·{" "}
              {fmtMoney(res?.result_day != null && price ? (res.result_day / price) * (market.price.value.eur ?? 0) : null, "EUR")}
            </p>
          )}
          <p className="small">Fórmulas: energia = W ÷ 1000 × horas × tarifa · receita líquida = bruta − taxas − custos · resultado = líquida − energia.</p>
        </div>
      </div>
    </div>
  );
}
