import React, { createContext, useCallback, useContext, useEffect, useState } from "react";
import { api, on } from "./services/api";
import type { AppSettings, Catalog, MiningSnapshot, Wallet } from "./services/types";
import { setLang } from "./i18n";

export type Page = "dashboard" | "hardware" | "coins" | "pools" | "wallets" | "mining" | "calculator" | "history" | "settings" | "help" | "pairing";

interface Toast { id: number; kind: "info" | "warn" | "err" | "ok"; text: string }

interface Ctx {
  settings: AppSettings;
  saveSettings: (s: AppSettings) => Promise<AppSettings>;
  snapshot: MiningSnapshot | null;
  catalog: Catalog | null;
  reloadCatalog: () => void;
  wallets: Wallet[];
  reloadWallets: () => Promise<void>;
  page: Page;
  go: (p: Page) => void;
  toast: (kind: Toast["kind"], text: string) => void;
  advanced: boolean;
}

const C = createContext<Ctx | null>(null);
export const useApp = () => {
  const c = useContext(C);
  if (!c) throw new Error("contexto ausente");
  return c;
};

export function AppProvider(props: { settings: AppSettings; children: React.ReactNode }) {
  const [settings, setSettings] = useState(props.settings);
  const [snapshot, setSnapshot] = useState<MiningSnapshot | null>(null);
  const [catalog, setCatalog] = useState<Catalog | null>(null);
  const [wallets, setWallets] = useState<Wallet[]>([]);
  const [page, setPage] = useState<Page>("dashboard");
  const [toasts, setToasts] = useState<Toast[]>([]);

  const toast = useCallback((kind: Toast["kind"], text: string) => {
    const id = Date.now() + Math.random();
    setToasts((t) => [...t.slice(-3), { id, kind, text }]);
    setTimeout(() => setToasts((t) => t.filter((x) => x.id !== id)), kind === "err" ? 12000 : 6000);
  }, []);

  const reloadWallets = useCallback(async () => setWallets(await api.wallets()), []);
  const reloadCatalog = useCallback(() => void api.catalog().then(setCatalog), []);

  useEffect(() => {
    setLang(settings.language);
  }, [settings.language]);

  useEffect(() => {
    reloadCatalog();
    reloadWallets();
    api.snapshot().then(setSnapshot);
    const un1 = on<MiningSnapshot>("mining-snapshot", setSnapshot);
    const un2 = on<{ level: string; message: string }>("miner-event", (e) => {
      toast(e.level === "error" ? "err" : e.level === "warning" ? "warn" : "info", e.message);
    });
    return () => {
      un1.then((f) => f());
      un2.then((f) => f());
    };
  }, [reloadCatalog, reloadWallets, toast]);

  const saveSettings = async (s: AppSettings) => {
    const saved = await api.saveSettings(s);
    setSettings(saved);
    return saved;
  };

  return (
    <C.Provider
      value={{ settings, saveSettings, snapshot, catalog, reloadCatalog, wallets, reloadWallets, page, go: setPage, toast, advanced: settings.ui_mode === "avancado" }}
    >
      {props.children}
      <div className="toast-area">
        {toasts.map((t) => (
          <div key={t.id} className={`alert ${t.kind}`} style={{ background: "var(--surface)" }}>
            {t.text}
          </div>
        ))}
      </div>
    </C.Provider>
  );
}
