import { useApp } from "../context";
import { api } from "../services/api";
import { Card, useLoad } from "../components/ui";
import { compatTag } from "./Hardware";
import { fmtDate, fmtHashrate, fmtMoney, fmtNum } from "../lib/format";
import { SourceLine } from "../components/mining";
import { t } from "../i18n";

export default function CoinsPage() {
  const { catalog, reloadCatalog, advanced } = useApp();
  const compat = useLoad(() => api.compatibility(), []);
  const market = useLoad(() => api.market(false), []);
  const bench = useLoad(() => api.latestBenchmark(), []);
  const m = market.data;
  return (
    <div className="stack" style={{ gap: 14 }}>
      <div className="page-head">
        <div><h1>{t("nav.coins")}</h1><p className="subtitle">Catálogo de moedas Proof of Work. Recomendações usam compatibilidade e dados reais — nunca só o preço.</p></div>
        {advanced && <button className="btn" onClick={() => { api.reloadCatalog().then(() => reloadCatalog()); }}>Recarregar catálogo</button>}
      </div>
      {catalog?.coins.map((c) => {
        const cc = compat.data?.find((x) => x.coin_id === c.id);
        return (
          <Card key={c.id} title={`${c.name} (${c.symbol})`} right={cc && compatTag(cc)}>
            <div className="grid g2">
              <table><tbody>
                <tr><th>Rede</th><td>{c.network}</td></tr>
                <tr><th>Algoritmo</th><td>{c.algorithm} ({c.consensus.toUpperCase()})</td></tr>
                <tr><th>Equipamentos</th><td>{c.devices.join(", ").toUpperCase()}</td></tr>
                <tr><th>Mineradores</th><td>{c.miners.join(", ") || "—"}</td></tr>
                <tr><th>Tempo de bloco</th><td>{c.block_time_seconds} s</td></tr>
                <tr><th>Recompensa</th><td className="small">{c.reward_info}</td></tr>
              </tbody></table>
              <div className="stack small">
                {c.requirements.notes.map((n) => <div key={n}>• {n}</div>)}
                <div>{c.docs.map((d) => <div key={d.url}><a href={d.url} target="_blank" rel="noreferrer">{d.title}</a></div>)}</div>
              </div>
            </div>
            {c.id === "monero" && m && (
              <div style={{ marginTop: 12 }}>
                <div className="grid g4">
                  <div className="stat"><div className="label">Cotação</div><div className="value">{fmtMoney(m.price?.value.brl, "BRL")}</div><div className="hint">{fmtMoney(m.price?.value.usd, "USD")} · {fmtMoney(m.price?.value.eur, "EUR")}</div></div>
                  <div className="stat"><div className="label">Dificuldade</div><div className="value">{fmtNum(m.network?.value.difficulty, 0)}</div></div>
                  <div className="stat"><div className="label">Hashrate da rede</div><div className="value">{fmtHashrate(m.network?.value.network_hashrate)}</div></div>
                  <div className="stat"><div className="label">Recompensa do bloco</div><div className="value">{fmtNum(m.network?.value.block_reward, 4)} XMR</div><div className="hint">altura {m.network?.value.height}</div></div>
                </div>
                <SourceLine market={m} />
                {bench.data && <p className="small">Sua medição: {fmtHashrate(bench.data.hashrate)} ({fmtDate(bench.data.ts)}). Veja a projeção completa na Calculadora.</p>}
              </div>
            )}
            {cc?.reasons.map((r) => <div key={r} className="small muted">• {r}</div>)}
          </Card>
        );
      })}
      <Card title="Classificação das opções disponíveis">
        <p className="small">
          A classificação (melhor desempenho, eficiência, menor consumo, melhor resultado líquido e melhor opção para PCs comuns) compara as combinações
          moeda × perfil compatíveis com o seu hardware, usando sua medição real, dificuldade e cotação atuais, taxa da pool, taxa do minerador e sua tarifa de energia.
        </p>
        <p className="small muted">
          Nesta versão existe um único perfil de mineração validado (Monero/RandomX em CPU), então ele é a recomendação em todas as categorias quando compatível.
          Novas moedas adicionadas ao catálogo entram automaticamente na comparação.
        </p>
      </Card>
      {advanced && <p className="small muted">Arquivos do catálogo: {catalog?.sources.join(" · ")}</p>}
    </div>
  );
}
