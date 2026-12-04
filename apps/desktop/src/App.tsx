import { useEffect, useState } from "react";
import {
  Activity, Calculator, Coins, Cpu, HelpCircle, History, LayoutDashboard, Pickaxe, Server, Settings as Cog, Smartphone, Wallet as WalletIcon,
} from "lucide-react";
import { AppProvider, Page, useApp } from "./context";
import { api, errMsg, on } from "./services/api";
import type { AppSettings } from "./services/types";
import { t } from "./i18n";
import { StatusBadge, Modal } from "./components/ui";
import logo from "../../../packages/documentation/brand/logo.svg";
import Wizard from "./pages/Wizard";
import Dashboard from "./pages/Dashboard";
import HardwarePage from "./pages/Hardware";
import CoinsPage from "./pages/Coins";
import PoolsPage from "./pages/Pools";
import WalletsPage from "./pages/Wallets";
import MiningPage from "./pages/Mining";
import CalculatorPage from "./pages/Calculator";
import HistoryPage from "./pages/History";
import SettingsPage from "./pages/Settings";
import HelpPage from "./pages/Help";
import PairingPage from "./pages/Pairing";

const NAV: { id: Page; icon: any; key: string; advancedOnly?: boolean }[] = [
  { id: "dashboard", icon: LayoutDashboard, key: "nav.dashboard" },
  { id: "mining", icon: Pickaxe, key: "nav.mining" },
  { id: "hardware", icon: Cpu, key: "nav.hardware" },
  { id: "coins", icon: Coins, key: "nav.coins" },
  { id: "pools", icon: Server, key: "nav.pools" },
  { id: "wallets", icon: WalletIcon, key: "nav.wallets" },
  { id: "calculator", icon: Calculator, key: "nav.calculator" },
  { id: "history", icon: History, key: "nav.history" },
  { id: "pairing", icon: Smartphone, key: "nav.pairing" },
  { id: "settings", icon: Cog, key: "nav.settings" },
  { id: "help", icon: HelpCircle, key: "nav.help" },
];

function PairRequestDialog() {
  const [req, setReq] = useState<any>(null);
  useEffect(() => {
    const a = on<any>("pair-request", setReq);
    const b = on<any>("pair-finished", (p) => setReq((r: any) => (r?.request_id === p.request_id ? null : r)));
    return () => {
      a.then((f) => f());
      b.then((f) => f());
    };
  }, []);
  if (!req) return null;
  const answer = (ok: boolean) => api.pairingAnswer(req.request_id, ok).finally(() => setReq(null));
  return (
    <Modal title="Autorizar smartphone?">
      <p>
        O aparelho <b>{req.info.device_name}</b> {req.info.device_model && <>({req.info.device_model})</>} no endereço <code>{req.info.remote_ip}</code> quer
        controlar a mineração deste computador.
      </p>
      <p>
        Confirme que o celular mostra o código <b style={{ fontSize: 20, letterSpacing: 3 }}>{req.info.short_code}</b>. Só autorize se for o seu aparelho.
      </p>
      <div className="row" style={{ justifyContent: "flex-end" }}>
        <button className="btn danger" onClick={() => answer(false)}>Recusar</button>
        <button className="btn primary" onClick={() => answer(true)}>Autorizar</button>
      </div>
    </Modal>
  );
}

function PortableBanner() {
  const [info, setInfo] = useState<{ wallet: string; pool_id: string; auto_start: boolean } | null>(null);
  useEffect(() => {
    api.appInfo().then((i: any) => i?.portable && setInfo(i.portable)).catch(() => {});
    const un = on<any>("portable-mode", (p) => p && setInfo(p));
    return () => void un.then((f) => f());
  }, []);
  if (!info) return null;
  return (
    <div className="alert info" style={{ marginBottom: 14, display: "flex", gap: 10, alignItems: "center" }}>
      <span className="tag blue">MODO PORTÁTIL</span>
      <span>
        Minerando para <b className="mono">{info.wallet}</b>{info.auto_start ? " (início automático)" : ""}. Tudo é salvo no pendrive.
        Para parar: feche esta janela ou remova o pendrive com segurança. Use somente nos seus próprios computadores.
      </span>
    </div>
  );
}

function Shell() {
  const { page, go, snapshot, settings, saveSettings, advanced } = useApp();
  const Pages: Record<Page, () => JSX.Element> = {
    dashboard: Dashboard, hardware: HardwarePage, coins: CoinsPage, pools: PoolsPage, wallets: WalletsPage, mining: MiningPage,
    calculator: CalculatorPage, history: HistoryPage, settings: SettingsPage, help: HelpPage, pairing: PairingPage,
  };
  const P = Pages[page];
  return (
    <div className="layout">
      <aside className="sidebar">
        <div className="brand">
          <img src={logo} alt="" />
          <span>CRYPTOMINER HUB</span>
        </div>
        {NAV.filter((n) => !n.advancedOnly || advanced).map((n) => (
          <button key={n.id} className={`nav-item ${page === n.id ? "active" : ""}`} onClick={() => go(n.id)}>
            <n.icon size={17} />
            {t(n.key)}
          </button>
        ))}
        <div className="spacer" />
        {snapshot && (
          <div style={{ padding: "8px 6px" }}>
            <StatusBadge state={snapshot.state} label={snapshot.state_label} />
          </div>
        )}
        <button
          className="nav-item"
          title="Alternar entre modo simples e avançado"
          onClick={() => saveSettings({ ...settings, ui_mode: advanced ? "simples" : "avancado" })}
        >
          <Activity size={17} />
          {advanced ? t("mode.advanced") : t("mode.simple")}
        </button>
      </aside>
      <main className="main">
        <PortableBanner />
        <P />
      </main>
      <PairRequestDialog />
    </div>
  );
}

export default function App() {
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => {
    api.getSettings().then(setSettings).catch((e) => setErr(errMsg(e)));
  }, []);
  if (err) return <div className="main"><div className="alert err">Falha ao iniciar: {err}</div></div>;
  if (!settings) return <div className="main muted">Carregando…</div>;
  if (!settings.first_run_done) {
    return (
      <AppProvider settings={settings}>
        <Wizard onDone={(s) => setSettings(s)} />
      </AppProvider>
    );
  }
  return (
    <AppProvider settings={settings} key="main">
      <Shell />
    </AppProvider>
  );
}
