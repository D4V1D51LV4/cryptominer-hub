//! Histórico consolidado e exportação de relatórios (CSV e XLSX).
//! O PDF é gerado pela interface a partir do mesmo `Report`.

use chm_storage::{Bucket, Db, EventRecord, Payment, SessionRecord};
use chrono::{Duration, Utc};
use rust_xlsxwriter::{Format, Workbook};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Report {
    pub generated_at: String,
    pub days: u32,
    pub sessions: Vec<SessionRecord>,
    pub hourly: Vec<Bucket>,
    pub daily: Vec<Bucket>,
    pub payments: Vec<Payment>,
    pub events: Vec<EventRecord>,
    pub totals: Totals,
    pub disclaimer: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Totals {
    pub sessions: usize,
    pub mining_hours: f64,
    pub avg_hashrate: Option<f64>,
    pub shares_accepted: i64,
    pub shares_rejected: i64,
    pub failures: i64,
    pub estimated_coin: f64,
    pub energy_kwh: f64,
    pub paid_by_pool: f64,
}

fn hours_between(a: &str, b: &Option<String>) -> f64 {
    let (Ok(s), Some(Ok(e))) = (chrono::DateTime::parse_from_rfc3339(a), b.as_ref().map(|x| chrono::DateTime::parse_from_rfc3339(x))) else { return 0.0 };
    (e - s).num_seconds().max(0) as f64 / 3600.0
}

pub fn build(db: &Db, days: u32) -> Result<Report, String> {
    let since = Utc::now() - Duration::days(days as i64);
    let since_s = since.to_rfc3339();
    let sessions: Vec<SessionRecord> = db.sessions(10_000).map_err(|e| e.to_string())?.into_iter().filter(|s| s.started_at >= since_s).collect();
    let payments: Vec<Payment> = db.payments(None).map_err(|e| e.to_string())?.into_iter().filter(|p| p.ts >= since_s).collect();
    let mut t = Totals { sessions: sessions.len(), ..Default::default() };
    let (mut hs, mut hw) = (0.0, 0.0);
    for s in &sessions {
        let h = hours_between(&s.started_at, &s.ended_at);
        t.mining_hours += h;
        if let Some(a) = s.avg_hashrate {
            hs += a * h;
            hw += h;
        }
        t.shares_accepted += s.shares_accepted;
        t.shares_rejected += s.shares_rejected;
        t.failures += s.failures;
        t.estimated_coin += s.estimated_coin.unwrap_or(0.0);
        t.energy_kwh += s.energy_kwh.unwrap_or(0.0);
    }
    t.avg_hashrate = (hw > 0.0).then(|| hs / hw);
    t.paid_by_pool = payments.iter().map(|p| p.amount).sum();
    Ok(Report {
        generated_at: Utc::now().to_rfc3339(),
        days,
        hourly: db.buckets("hour", since).map_err(|e| e.to_string())?,
        daily: db.buckets("day", since).map_err(|e| e.to_string())?,
        events: db.events(500).map_err(|e| e.to_string())?.into_iter().filter(|e| e.ts >= since_s).collect(),
        sessions,
        payments,
        totals: t,
        disclaimer: "Valores 'estimados' são projeções do aplicativo e NÃO representam pagamentos. Pagamentos são os informados pela pool.".into(),
    })
}

fn csv_field(s: &str) -> String {
    // Também neutraliza injeção de fórmulas em planilhas (=, +, -, @).
    let s = if s.starts_with(['=', '+', '-', '@']) { format!("'{s}") } else { s.to_string() };
    if s.contains([';', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s
    }
}

fn opt(v: Option<f64>) -> String {
    v.map(|x| format!("{x:.2}")).unwrap_or_default()
}

/// CSV com ponto e vírgula (padrão do Excel em português).
pub fn to_csv(r: &Report) -> String {
    let mut o = String::new();
    o.push_str(&format!("CryptoMiner Hub - relatório de {} dias;gerado em {}\n", r.days, r.generated_at));
    o.push_str(&format!("{}\n\n", csv_field(&r.disclaimer)));
    o.push_str("SESSÕES\nInício;Fim;Moeda;Algoritmo;Minerador;Versão;Pool;Perfil;Hashrate médio (H/s);Hashrate máx (H/s);Shares aceitas;Shares rejeitadas;Falhas;Temp. máx (°C);Energia (kWh);Moeda estimada;Motivo do fim\n");
    for s in &r.sessions {
        let row = [
            s.started_at.clone(),
            s.ended_at.clone().unwrap_or_default(),
            s.coin.clone(),
            s.algorithm.clone(),
            s.miner.clone(),
            s.miner_version.clone(),
            s.pool_host.clone(),
            s.profile.clone(),
            opt(s.avg_hashrate),
            opt(s.max_hashrate),
            s.shares_accepted.to_string(),
            s.shares_rejected.to_string(),
            s.failures.to_string(),
            opt(s.max_temp_c),
            s.energy_kwh.map(|x| format!("{x:.3}")).unwrap_or_default(),
            s.estimated_coin.map(|x| format!("{x:.8}")).unwrap_or_default(),
            s.end_reason.clone().unwrap_or_default(),
        ];
        o.push_str(&row.iter().map(|x| csv_field(x)).collect::<Vec<_>>().join(";"));
        o.push('\n');
    }
    o.push_str("\nPOR DIA (UTC)\nDia;Hashrate médio;Hashrate máx;CPU média (%);Temp. média (°C);Temp. máx (°C);GPU média (%);Potência média (W);Amostras\n");
    for b in &r.daily {
        o.push_str(&format!(
            "{};{};{};{};{};{};{};{};{}\n",
            b.period,
            opt(b.avg_hashrate),
            opt(b.max_hashrate),
            opt(b.avg_cpu_usage),
            opt(b.avg_cpu_temp),
            opt(b.max_cpu_temp),
            opt(b.avg_gpu_usage),
            opt(b.avg_power_w),
            b.samples
        ));
    }
    o.push_str("\nPAGAMENTOS INFORMADOS PELA POOL\nData;Pool;Valor;Transação\n");
    for p in &r.payments {
        o.push_str(&format!("{};{};{:.8};{}\n", p.ts, csv_field(&p.pool_id), p.amount, p.tx_hash));
    }
    o
}

pub fn to_xlsx(r: &Report, path: &Path) -> Result<(), String> {
    let mut wb = Workbook::new();
    let bold = Format::new().set_bold();
    let e = |x: rust_xlsxwriter::XlsxError| x.to_string();

    let ws = wb.add_worksheet().set_name("Resumo").map_err(e)?;
    let rows: Vec<(&str, String)> = vec![
        ("Relatório (dias)", r.days.to_string()),
        ("Gerado em", r.generated_at.clone()),
        ("Sessões", r.totals.sessions.to_string()),
        ("Horas minerando", format!("{:.2}", r.totals.mining_hours)),
        ("Hashrate médio (H/s)", opt(r.totals.avg_hashrate)),
        ("Shares aceitas", r.totals.shares_accepted.to_string()),
        ("Shares rejeitadas", r.totals.shares_rejected.to_string()),
        ("Falhas", r.totals.failures.to_string()),
        ("Moeda ESTIMADA (projeção)", format!("{:.8}", r.totals.estimated_coin)),
        ("Energia estimada (kWh)", format!("{:.3}", r.totals.energy_kwh)),
        ("Pago pela pool (registrado)", format!("{:.8}", r.totals.paid_by_pool)),
        ("Aviso", r.disclaimer.clone()),
    ];
    for (i, (k, v)) in rows.iter().enumerate() {
        ws.write_with_format(i as u32, 0, *k, &bold).map_err(e)?;
        ws.write(i as u32, 1, v.as_str()).map_err(e)?;
    }
    ws.set_column_width(0, 30).map_err(e)?;

    let ws = wb.add_worksheet().set_name("Sessões").map_err(e)?;
    let head = ["Início", "Fim", "Moeda", "Algoritmo", "Minerador", "Versão", "Pool", "Perfil", "Hashrate médio", "Hashrate máx", "Aceitas", "Rejeitadas", "Falhas", "Temp. máx", "kWh", "Moeda estimada", "Motivo"];
    for (c, h) in head.iter().enumerate() {
        ws.write_with_format(0, c as u16, *h, &bold).map_err(e)?;
    }
    for (i, s) in r.sessions.iter().enumerate() {
        let row = (i + 1) as u32;
        ws.write(row, 0, s.started_at.as_str()).map_err(e)?;
        ws.write(row, 1, s.ended_at.clone().unwrap_or_default()).map_err(e)?;
        ws.write(row, 2, s.coin.as_str()).map_err(e)?;
        ws.write(row, 3, s.algorithm.as_str()).map_err(e)?;
        ws.write(row, 4, s.miner.as_str()).map_err(e)?;
        ws.write(row, 5, s.miner_version.as_str()).map_err(e)?;
        ws.write(row, 6, s.pool_host.as_str()).map_err(e)?;
        ws.write(row, 7, s.profile.as_str()).map_err(e)?;
        if let Some(v) = s.avg_hashrate { ws.write(row, 8, v).map_err(e)?; }
        if let Some(v) = s.max_hashrate { ws.write(row, 9, v).map_err(e)?; }
        ws.write(row, 10, s.shares_accepted as f64).map_err(e)?;
        ws.write(row, 11, s.shares_rejected as f64).map_err(e)?;
        ws.write(row, 12, s.failures as f64).map_err(e)?;
        if let Some(v) = s.max_temp_c { ws.write(row, 13, v).map_err(e)?; }
        if let Some(v) = s.energy_kwh { ws.write(row, 14, v).map_err(e)?; }
        if let Some(v) = s.estimated_coin { ws.write(row, 15, v).map_err(e)?; }
        ws.write(row, 16, s.end_reason.clone().unwrap_or_default()).map_err(e)?;
    }

    for (name, data) in [("Por hora", &r.hourly), ("Por dia", &r.daily)] {
        let ws = wb.add_worksheet().set_name(name).map_err(e)?;
        let head = ["Período (UTC)", "Hashrate médio", "Hashrate máx", "CPU %", "Temp. média", "Temp. máx", "GPU %", "Potência W", "Amostras"];
        for (c, h) in head.iter().enumerate() {
            ws.write_with_format(0, c as u16, *h, &bold).map_err(e)?;
        }
        for (i, b) in data.iter().enumerate() {
            let row = (i + 1) as u32;
            ws.write(row, 0, b.period.as_str()).map_err(e)?;
            for (c, v) in [b.avg_hashrate, b.max_hashrate, b.avg_cpu_usage, b.avg_cpu_temp, b.max_cpu_temp, b.avg_gpu_usage, b.avg_power_w].iter().enumerate() {
                if let Some(v) = v {
                    ws.write(row, (c + 1) as u16, *v).map_err(e)?;
                }
            }
            ws.write(row, 8, b.samples as f64).map_err(e)?;
        }
    }

    let ws = wb.add_worksheet().set_name("Pagamentos (pool)").map_err(e)?;
    for (c, h) in ["Data", "Pool", "Valor", "Transação"].iter().enumerate() {
        ws.write_with_format(0, c as u16, *h, &bold).map_err(e)?;
    }
    for (i, p) in r.payments.iter().enumerate() {
        let row = (i + 1) as u32;
        ws.write(row, 0, p.ts.as_str()).map_err(e)?;
        ws.write(row, 1, p.pool_id.as_str()).map_err(e)?;
        ws.write(row, 2, p.amount).map_err(e)?;
        ws.write(row, 3, p.tx_hash.as_str()).map_err(e)?;
    }
    wb.save(path).map_err(e)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chm_storage::{Sample, SessionRecord};

    #[test]
    fn report_exports() {
        let db = Db::open_in_memory().unwrap();
        let id = db.start_session(&SessionRecord { started_at: Utc::now().to_rfc3339(), coin: "monero".into(), algorithm: "rx/0".into(), miner: "xmrig".into(), miner_version: "6.27.0".into(), pool_id: "=cmd".into(), pool_host: "h".into(), profile: "Econômico".into(), ..Default::default() }).unwrap();
        db.add_sample(&Sample { session_id: Some(id), ts: Utc::now().to_rfc3339(), hashrate: Some(500.0), ..Default::default() }).unwrap();
        db.update_session(&SessionRecord { id, ended_at: Some(Utc::now().to_rfc3339()), avg_hashrate: Some(500.0), shares_accepted: 3, ..Default::default() }).unwrap();
        let r = build(&db, 7).unwrap();
        assert_eq!(r.totals.sessions, 1);
        let csv = to_csv(&r);
        assert!(csv.contains("SESSÕES"));
        assert!(csv.contains("500.00"));
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("r.xlsx");
        to_xlsx(&r, &p).unwrap();
        assert!(std::fs::metadata(&p).unwrap().len() > 1000);
    }

    #[test]
    fn csv_formula_injection_neutralized() {
        assert_eq!(csv_field("=HYPERLINK(1)"), "'=HYPERLINK(1)");
        assert_eq!(csv_field("a;b"), "\"a;b\"");
    }
}
