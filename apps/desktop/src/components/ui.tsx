import React, { useEffect, useState } from "react";
import type { MiningStateName } from "../services/types";

export function Card(props: { title?: React.ReactNode; children: React.ReactNode; className?: string; right?: React.ReactNode }) {
  return (
    <div className={`card ${props.className ?? ""}`}>
      {(props.title || props.right) && (
        <div className="row between" style={{ marginBottom: 10 }}>
          {props.title ? <h3 style={{ margin: 0 }}>{props.title}</h3> : <span />}
          {props.right}
        </div>
      )}
      {props.children}
    </div>
  );
}

export function Stat(props: { label: React.ReactNode; value: React.ReactNode; hint?: React.ReactNode; color?: string }) {
  return (
    <div className="card tight stat">
      <div className="label">{props.label}</div>
      <div className="value" style={{ color: props.color }}>{props.value}</div>
      {props.hint && <div className="hint">{props.hint}</div>}
    </div>
  );
}

export function StatusBadge({ state, label }: { state: MiningStateName; label: string }) {
  return (
    <span className={`status ${state}`}>
      <span className="dot" />
      {label}
    </span>
  );
}

export function Tip({ text }: { text: string }) {
  return <span className="tip" title={text}>?</span>;
}

export function Alert({ kind, children }: { kind: "warn" | "err" | "info" | "ok"; children: React.ReactNode }) {
  return <div className={`alert ${kind}`}>{children}</div>;
}

export function Modal(props: { title: string; children: React.ReactNode; onClose?: () => void }) {
  return (
    <div className="modal-back" onClick={props.onClose}>
      <div className="modal" onClick={(e) => e.stopPropagation()}>
        <h2>{props.title}</h2>
        {props.children}
      </div>
    </div>
  );
}

export function Confirm(props: { title: string; message: React.ReactNode; confirmLabel: string; danger?: boolean; onConfirm: () => void; onCancel: () => void }) {
  return (
    <Modal title={props.title} onClose={props.onCancel}>
      <div style={{ marginBottom: 18 }}>{props.message}</div>
      <div className="row" style={{ justifyContent: "flex-end" }}>
        <button className="btn" onClick={props.onCancel}>Cancelar</button>
        <button className={`btn ${props.danger ? "danger" : "primary"}`} onClick={props.onConfirm}>{props.confirmLabel}</button>
      </div>
    </Modal>
  );
}

/** Executa uma ação assíncrona controlando "carregando" e erro. */
export function useAction() {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  async function run<T>(fn: () => Promise<T>): Promise<T | undefined> {
    setBusy(true);
    setError(null);
    try {
      return await fn();
    } catch (e: any) {
      setError(typeof e === "string" ? e : e?.message ?? String(e));
      return undefined;
    } finally {
      setBusy(false);
    }
  }
  return { busy, error, setError, run };
}

export function useLoad<T>(fn: () => Promise<T>, deps: any[] = []) {
  const [data, setData] = useState<T | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [n, setN] = useState(0);
  useEffect(() => {
    let alive = true;
    fn()
      .then((d) => alive && (setData(d), setError(null)))
      .catch((e) => alive && setError(typeof e === "string" ? e : String(e)));
    return () => {
      alive = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [...deps, n]);
  return { data, error, reload: () => setN((x) => x + 1), setData };
}
