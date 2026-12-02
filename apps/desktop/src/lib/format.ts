// Formatação em pt-BR (pura, testável).

export function fmtHashrate(h: number | null | undefined): string {
  if (h === null || h === undefined || !isFinite(h)) return "—";
  const units = ["H/s", "kH/s", "MH/s", "GH/s", "TH/s", "PH/s"];
  let v = h;
  let i = 0;
  while (v >= 1000 && i < units.length - 1) {
    v /= 1000;
    i++;
  }
  return `${v.toLocaleString("pt-BR", { maximumFractionDigits: v < 10 ? 2 : 1 })} ${units[i]}`;
}

export function fmtMoney(v: number | null | undefined, currency = "BRL"): string {
  if (v === null || v === undefined || !isFinite(v)) return "—";
  const abs = Math.abs(v);
  const digits = abs > 0 && abs < 0.1 ? 4 : 2;
  return v.toLocaleString("pt-BR", { style: "currency", currency, minimumFractionDigits: digits, maximumFractionDigits: digits });
}

export function fmtCoin(v: number | null | undefined, symbol = "XMR"): string {
  if (v === null || v === undefined || !isFinite(v)) return "—";
  return `${v.toLocaleString("pt-BR", { maximumFractionDigits: 8, minimumFractionDigits: v === 0 ? 0 : 6 })} ${symbol}`;
}

export function fmtNum(v: number | null | undefined, digits = 1): string {
  if (v === null || v === undefined || !isFinite(v)) return "—";
  return v.toLocaleString("pt-BR", { maximumFractionDigits: digits });
}

export function fmtDuration(seconds: number | null | undefined): string {
  if (!seconds || seconds < 0) return "0 s";
  const d = Math.floor(seconds / 86400);
  const h = Math.floor((seconds % 86400) / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  const s = Math.floor(seconds % 60);
  if (d) return `${d} d ${h} h`;
  if (h) return `${h} h ${m} min`;
  if (m) return `${m} min ${s} s`;
  return `${s} s`;
}

export function fmtDate(iso: string | null | undefined): string {
  if (!iso) return "—";
  const d = new Date(iso);
  if (isNaN(d.getTime())) return iso;
  return d.toLocaleString("pt-BR");
}

export function fmtTemp(c: number | null | undefined): string {
  if (c === null || c === undefined) return "indisponível";
  return `${c.toFixed(0)} °C`;
}

/** Custo de energia: W / 1000 × horas × tarifa (fórmula do enunciado). */
export function energyCost(watts: number, hours: number, tariff: number): number {
  return (watts / 1000) * hours * tariff;
}
