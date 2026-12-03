import { useEffect, useState } from "react";
import { useApp } from "../context";
import { api, errMsg, on } from "../services/api";
import type { AppSettings, CoinCompat, HardwareReport, Profile } from "../services/types";
import { Alert, Card, useAction } from "../components/ui";
import { EstimateSummary, MinerInstallCard, PoolCard, ProfilePicker, WalletForm, useEstimate } from "../components/mining";
import { fmtHashrate } from "../lib/format";
import { t } from "../i18n";
import logo from "../../../../packages/documentation/brand/logo.svg";

const TITLES = [
  "Boas-vindas",
  "Análise do computador",
  "Escolha da moeda",
  "Sua carteira",
  "Escolha da pool",
  "Desempenho",
  "Simulação financeira",
  "Confirmação",
  "Iniciar",
];

export default function Wizard({ onDone }: { onDone: (s: AppSettings) => void }) {
  const { settings, saveSettings, catalog, wallets } = useApp();
  const [step, setStep] = useState(0);
  const [hw, setHw] = useState<HardwareReport | null>(null);
  const [compat, setCompat] = useState<CoinCompat[] | null>(null);
  const [coinId, setCoinId] = useState<string | null>(null);
  const [walletId, setWalletId] = useState<number | null>(null);
  const [poolId, setPoolId] = useState<string | null>(null);
  const [server, setServer] = useState(0);
  const [profile, setProfile] = useState<Profile>("equilibrado");
  const [bench, setBench] = useState<number | null>(null);
  const [benchMsg, setBenchMsg] = useState<string | null>(null);
  const [minerReady, setMinerReady] = useState(false);
  const [watts, setWatts] = useState<string>("");
  const [tariff, setTariff] = useState<string>("");
  const [agree, setAgree] = useState(false);
  const { busy, error, run, setError } = useAction();

  useEffect(() => {
    if (step === 1 && !hw) {
      api.detectHardware(true).then(setHw).catch((e) => setError(errMsg(e)));
      api.compatibility().then(setCompat).catch(() => {});
    }
  }, [step]);
  useEffect(() => {
    api.latestBenchmark().then((b) => b && setBench(b.hashrate));
    api.miners().then((l) => setMinerReady(!!l.find((m) => m.id === "xmrig")?.active));
    const un = on<string>("bench-progress", setBenchMsg);
    return () => void un.then((f) => f());
  }, []);

  // Pré-seleções: evita que o iniciante fique "travado" sem perceber que precisa clicar.
  useEffect(() => {
    const ok = compat?.filter((c) => c.status === "compatible" || c.status === "limited") ?? [];
    if (!coinId && ok.length === 1) setCoinId(ok[0].coin_id);
  }, [compat]);
  useEffect(() => {
    if (!coinId) return;
    if (!walletId) {
      const own = wallets.filter((w) => w.coin === coinId);
      if (own.length === 1) setWalletId(own[0].id);
    }
    if (!poolId) {
      const rec = sortedPools(coinId).find((p) => p.kind === "pool");
      if (rec) setPoolId(rec.id);
    }
  }, [coinId, wallets, catalog]);

  // Ordem de recomendação definida no catálogo da moeda (ex.: SupportXMR primeiro);
  // pools cadastradas pelo usuário vêm depois.
  function sortedPools(cid: string | null) {
    const order = catalog?.coins.find((c) => c.id === cid)?.pools ?? [];
    const rank = (id: string) => (order.indexOf(id) === -1 ? 999 : order.indexOf(id));
    return (catalog?.pools.filter((p) => p.coin === cid) ?? []).slice().sort((a, b) => rank(a.id) - rank(b.id));
  }
  const pools = sortedPools(coinId);
  const pool = pools.find((p) => p.id === poolId) ?? null;
  const wallet = wallets.find((w) => w.id === walletId) ?? null;
  const est = useEstimate(bench, pool?.fee_percent ?? null, settings.energy.currency, watts ? Number(watts) : null, tariff ? Number(tariff) : null);

  const canNext = [
    true,
    !!hw,
    !!coinId,
    !!walletId,
    !!poolId,
    true,
    true,
    agree && minerReady,
    false,
  ][step];
  const blockedHint = [
    "",
    "Aguarde a análise do computador terminar.",
    "Clique na moeda que deseja minerar para selecioná-la.",
    "Escolha uma carteira cadastrada ou cadastre a sua e clique em \"Salvar carteira\".",
    "Clique em uma pool para selecioná-la.",
    "",
    "",
    !minerReady ? "Instale o minerador oficial na etapa anterior (Simulação financeira)." : "Marque a caixa de confirmação para continuar.",
    "",
  ][step];

  async function persist(): Promise<AppSettings> {
    return saveSettings({
      ...settings,
      first_run_done: true,
      profile,
      active_wallet_id: walletId,
      active_pool_id: poolId,
      active_server_index: server,
      energy: { ...settings.energy, watts: watts ? Number(watts) : settings.energy.watts, tariff_per_kwh: tariff ? Number(tariff) : settings.energy.tariff_per_kwh },
    });
  }

  return (
    <div className="main">
      <div className="wizard">
        <div className="row" style={{ marginBottom: 14 }}>
          <img src={logo} width={40} alt="" />
          <div>
            <h1>CryptoMiner Hub</h1>
            <p className="subtitle">Etapa {step + 1} de 9 — {TITLES[step]}</p>
          </div>
        </div>
        <div className="steps">{TITLES.map((_, i) => <div key={i} className={i <= step ? "done" : ""} />)}</div>

        {step === 0 && (
          <Card>
            <h2>O que é mineração?</h2>
            <p>
              Redes como a do <b>Monero (XMR)</b> são mantidas por computadores que fazem cálculos para validar transações. Quem contribui com esse trabalho
              recebe uma pequena recompensa na própria moeda. Esse trabalho se chama <b>mineração</b>.
            </p>
            <p>
              Com este aplicativo, seu computador faz parte desse trabalho através de uma <b>pool</b> (um grupo de mineradores que divide as recompensas).
              As recompensas vão direto para a <b>sua carteira</b>, nunca para o aplicativo.
            </p>
            <Alert kind="warn">
              Mineração consome energia e aquece o computador. Em PCs comuns o ganho costuma ser pequeno e pode ser <b>menor que o custo da energia</b>.
              O aplicativo mostra estimativas honestas, mas não existe ganho garantido.
            </Alert>
            <p className="small muted">
              Nada será minerado sem que você clique em “Iniciar mineração”. Você pode parar a qualquer momento. O minerador nunca é escondido.
            </p>
          </Card>
        )}

        {step === 1 && (
          <Card title="Análise do computador (nada é minerado nesta etapa)">
            {!hw ? <p className="muted">Analisando o hardware…</p> : (
              <div className="stack">
                <div className="grid g2">
                  <div><b>Processador:</b> {hw.cpu.brand}<div className="small muted">{hw.cpu.physical_cores ?? "?"} núcleos / {hw.cpu.logical_threads} threads · AES: {hw.cpu.features.aes ? "sim" : "não"}</div></div>
                  <div><b>Memória:</b> {(hw.memory.total_mb / 1024).toFixed(1)} GB<div className="small muted">{(hw.memory.available_mb / 1024).toFixed(1)} GB livres agora</div></div>
                  <div><b>Placa de vídeo:</b> {hw.gpus.map((g) => g.name).join(", ") || "não identificada"}</div>
                  <div><b>Sistema:</b> {hw.os.version || hw.os.name} ({hw.os.arch})</div>
                </div>
                {hw.warnings.map((w) => <Alert key={w} kind="warn">{w}</Alert>)}
              </div>
            )}
          </Card>
        )}

        {step === 2 && (
          <div className="stack">
            <p className="muted">Mostramos apenas moedas compatíveis com este computador. Clique na moeda para selecioná-la.</p>
            {compat?.filter((c) => c.status === "compatible" || c.status === "limited").map((c) => (
              <button key={c.coin_id} className={`choice ${coinId === c.coin_id ? "selected" : ""}`} onClick={() => { setCoinId(c.coin_id); setPoolId(null); }}>
                <div className="row between">
                  <b>{coinId === c.coin_id ? "✓ " : ""}{c.coin_name} ({c.symbol})</b>
                  <span className="row">
                    {coinId === c.coin_id && <span className="tag blue">selecionada</span>}
                    <span className={`tag ${c.status === "compatible" ? "reg" : "est"}`}>{c.status === "compatible" ? "compatível" : "compatível com limitações"}</span>
                  </span>
                </div>
                <div className="small" style={{ marginTop: 6 }}>Algoritmo {c.algorithm} · {c.device} · {c.reasons.join(" ")}</div>
                {c.warnings.map((w) => <div key={w} className="small warn-text">• {w}</div>)}
              </button>
            ))}
            {compat && compat.filter((c) => c.status === "compatible" || c.status === "limited").length === 0 && (
              <Alert kind="err">Nenhuma moeda compatível foi encontrada para este computador.</Alert>
            )}
            {compat?.filter((c) => c.status === "monitor-only").map((c) => (
              <div key={c.coin_id} className="small muted">• {c.coin_name}: {c.reasons.join(" ")}</div>
            ))}
          </div>
        )}

        {step === 3 && coinId && (
          <div className="stack">
            {wallets.filter((w) => w.coin === coinId).length > 0 && (
              <Card title="Usar carteira já cadastrada">
                <div className="stack">
                  {wallets.filter((w) => w.coin === coinId).map((w) => (
                    <button key={w.id} className={`choice ${walletId === w.id ? "selected" : ""}`} onClick={() => setWalletId(w.id)}>
                      <b>{w.name}</b> <span className="mono small muted">{w.address.slice(0, 12)}…{w.address.slice(-8)}</span>
                    </button>
                  ))}
                </div>
              </Card>
            )}
            <Card title="Cadastrar carteira">
              <p className="small">
                Não tem carteira Monero? Baixe a carteira oficial em <a href="https://www.getmonero.org/downloads/" target="_blank" rel="noreferrer">getmonero.org/downloads</a> (ou
                use uma carteira reconhecida como Cake Wallet ou Feather Wallet), crie a carteira e <b>guarde a frase-semente em papel, longe do computador</b>.
                Depois, copie o <b>endereço de recebimento</b> e cole abaixo.
              </p>
              <WalletForm coinId={coinId} onSaved={(id) => setWalletId(id)} />
            </Card>
          </div>
        )}

        {step === 4 && (
          <div className="stack">
            <Alert kind="info">Clique em uma pool para selecioná-la. Recomendada para começar: <b>SupportXMR</b> (já vem selecionada). Pools são serviços de terceiros: as regras, taxas e disponibilidade podem mudar.</Alert>
            {pools.filter((p) => p.kind === "pool").map((p) => (
              <PoolCard key={p.id} pool={p} selected={poolId === p.id} onSelect={() => { setPoolId(p.id); setServer(0); }} serverIndex={poolId === p.id ? server : 0} onServer={setServer} />
            ))}
            <details>
              <summary className="muted">Opções avançadas (exigem nó próprio)</summary>
              <div className="stack" style={{ marginTop: 10 }}>
                {pools.filter((p) => p.kind !== "pool").map((p) => (
                  <PoolCard key={p.id} pool={p} selected={poolId === p.id} onSelect={() => { setPoolId(p.id); setServer(0); }} serverIndex={poolId === p.id ? server : 0} onServer={setServer} />
                ))}
              </div>
            </details>
          </div>
        )}

        {step === 5 && (
          <div className="stack">
            <ProfilePicker value={profile} onChange={setProfile} />
            <Alert kind="info">
              Recomendação para iniciantes: <b>Equilibrado</b> em computadores de mesa e <b>Econômico</b> em notebooks. Em notebooks, a mineração pausa
              automaticamente quando o aparelho estiver só na bateria.
            </Alert>
          </div>
        )}

        {step === 6 && (
          <div className="stack">
            <MinerInstallCard onReady={() => setMinerReady(true)} />
            <Card title="Medir o desempenho real (opcional, 1 a 3 minutos)">
              <p className="small">
                Para estimar ganhos precisamos saber quantos cálculos por segundo (hashrate) seu computador faz. A medição usa o teste embutido do XMRig,
                <b> sem conectar à pool e sem minerar</b>. O computador ficará mais lento durante o teste.
              </p>
              <div className="row">
                <button className="btn" disabled={!minerReady || busy} onClick={() => run(async () => { const r = await api.benchmark(profile); setBench(r.hashrate); })}>
                  {busy ? "Medindo…" : "Medir desempenho"}
                </button>
                {bench && <span>Resultado: <b>{fmtHashrate(bench)}</b> (perfil {t(`profile.${profile}`)})</span>}
                {busy && benchMsg && <span className="small muted">{benchMsg}</span>}
              </div>
              {error && <div style={{ marginTop: 8 }}><Alert kind="err">{error}</Alert></div>}
            </Card>
            <Card title="Custo de energia">
              <div className="grid g2">
                <label className="field">Consumo do computador minerando (W)<input type="number" min={0} value={watts} onChange={(e) => setWatts(e.target.value)} placeholder="ex.: confira na fonte ou medidor de tomada" /></label>
                <label className="field">Tarifa de energia ({settings.energy.currency}/kWh)<input type="number" min={0} step="0.01" value={tariff} onChange={(e) => setTariff(e.target.value)} placeholder="veja na sua conta de luz" /></label>
              </div>
            </Card>
            {bench ? (
              <EstimateSummary hashrate={bench} res={est.res} currency={settings.energy.currency} market={est.market} hashrateSource="medição real deste PC" />
            ) : (
              <Alert kind="warn">Sem medição de desempenho ainda não é possível estimar ganhos. Você pode medir agora ou pular; a estimativa aparecerá no painel durante a mineração.</Alert>
            )}
          </div>
        )}

        {step === 7 && (
          <Card title="Confira antes de começar">
            <table>
              <tbody>
                <tr><th>Moeda</th><td>{catalog?.coins.find((c) => c.id === coinId)?.name}</td></tr>
                <tr><th>Carteira</th><td>{wallet?.name} <span className="mono small">{wallet?.address}</span></td></tr>
                <tr><th>Pool</th><td>{pool?.name} — {pool?.servers[server]?.host}:{pool?.servers[server]?.port}</td></tr>
                <tr><th>Perfil</th><td>{t(`profile.${profile}`)}</td></tr>
                <tr><th>Minerador</th><td>{minerReady ? "XMRig oficial instalado e verificado" : <span className="err-text">instale o minerador na etapa anterior</span>}</td></tr>
                <tr><th>Equipamento</th><td>{settings.worker_name}</td></tr>
              </tbody>
            </table>
            <label className="row" style={{ marginTop: 14 }}>
              <input type="checkbox" checked={agree} onChange={(e) => setAgree(e.target.checked)} />
              <span>Conferi o endereço da carteira, entendo que pools são serviços de terceiros e que os ganhos não são garantidos.</span>
            </label>
          </Card>
        )}

        {step === 8 && (
          <Card>
            <div style={{ textAlign: "center", padding: "20px 0" }}>
              <p>Tudo pronto. Ao clicar, o XMRig será iniciado de forma visível e você acompanhará tudo pelo painel.</p>
              <button className="btn green big" disabled={busy} onClick={() => run(async () => {
                const s = await persist();
                await api.start({ coin_id: coinId!, wallet_id: walletId!, pool_id: poolId!, server_index: server, profile });
                onDone(s);
              })}>{t("btn.start")}</button>
              <div style={{ marginTop: 14 }}>
                <button className="btn" onClick={() => run(async () => onDone(await persist()))}>Concluir sem iniciar agora</button>
              </div>
              {error && <div style={{ marginTop: 12, textAlign: "left" }}><Alert kind="err">{error}</Alert></div>}
            </div>
          </Card>
        )}

        <div className="row between" style={{ marginTop: 18 }}>
          <button className="btn" disabled={step === 0} onClick={() => { setError(null); setStep(step - 1); }}>{t("btn.back")}</button>
          <div className="row">
            {!canNext && blockedHint && <span className="small warn-text">{blockedHint}</span>}
            {step < 8 && <button className="btn primary" disabled={!canNext} onClick={() => { setError(null); setStep(step + 1); }}>{t("btn.next")}</button>}
          </div>
        </div>
      </div>
    </div>
  );
}
