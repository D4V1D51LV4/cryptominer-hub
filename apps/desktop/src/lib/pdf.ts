// Relatório PDF gerado localmente (jsPDF). Fontes padrão do PDF suportam acentos do português.
import { jsPDF } from "jspdf";
import autoTable from "jspdf-autotable";
import type { Report } from "../services/types";
import { fmtDate, fmtNum } from "./format";

export function reportPdfBase64(r: Report): string {
  const doc = new jsPDF({ unit: "pt", format: "a4" });
  doc.setFontSize(16);
  doc.text("CryptoMiner Hub — Relatório de mineração", 40, 50);
  doc.setFontSize(10);
  doc.text(`Período: últimos ${r.days} dias · gerado em ${fmtDate(r.generated_at)}`, 40, 68);
  doc.setTextColor(150, 100, 0);
  doc.text(doc.splitTextToSize(r.disclaimer, 515), 40, 84);
  doc.setTextColor(0, 0, 0);
  const t = r.totals;
  autoTable(doc, {
    startY: 104,
    head: [["Resumo", "Valor"]],
    body: [
      ["Sessões", String(t.sessions)],
      ["Horas minerando", fmtNum(t.mining_hours, 2)],
      ["Hashrate médio", t.avg_hashrate ? `${fmtNum(t.avg_hashrate, 1)} H/s` : "—"],
      ["Shares aceitas / rejeitadas", `${t.shares_accepted} / ${t.shares_rejected}`],
      ["Falhas do minerador", String(t.failures)],
      ["Moeda ESTIMADA (projeção)", `${t.estimated_coin.toFixed(8)} XMR`],
      ["Energia estimada", `${fmtNum(t.energy_kwh, 3)} kWh`],
      ["Pago pela pool (registrado)", `${t.paid_by_pool.toFixed(8)} XMR`],
    ],
    styles: { fontSize: 9 },
  });
  autoTable(doc, {
    head: [["Início", "Fim", "Pool", "Perfil", "H/s médio", "Aceitas", "Rejeit.", "Falhas", "Motivo"]],
    body: r.sessions.map((s) => [fmtDate(s.started_at), fmtDate(s.ended_at), s.pool_host, s.profile, fmtNum(s.avg_hashrate, 0), s.shares_accepted, s.shares_rejected, s.failures, s.end_reason ?? ""]),
    styles: { fontSize: 7 },
  });
  autoTable(doc, {
    head: [["Dia (UTC)", "H/s médio", "H/s máx", "CPU %", "Temp. máx", "Amostras"]],
    body: r.daily.map((b) => [b.period, fmtNum(b.avg_hashrate, 0), fmtNum(b.max_hashrate, 0), fmtNum(b.avg_cpu_usage, 0), b.max_cpu_temp != null ? fmtNum(b.max_cpu_temp, 0) : "—", b.samples]),
    styles: { fontSize: 8 },
  });
  autoTable(doc, {
    head: [["Pagamento (pool)", "Pool", "Valor XMR", "Transação"]],
    body: r.payments.length ? r.payments.map((p) => [fmtDate(p.ts), p.pool_id, p.amount.toFixed(8), p.tx_hash.slice(0, 20) + "…"]) : [["Nenhum pagamento registrado", "", "", ""]],
    styles: { fontSize: 8 },
  });
  return doc.output("datauristring").split(",")[1];
}
