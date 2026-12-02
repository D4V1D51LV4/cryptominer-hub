//! Fórmulas (todas por dia, salvo indicação):
//!
//! * moedas/dia (bruto)  = hashrate × segundos_minerando / dificuldade × recompensa_do_bloco
//! * receita bruta       = moedas/dia × cotação
//! * taxas               = receita bruta × (taxa_pool% + taxa_minerador%)
//! * custo de energia    = potência(W) / 1000 × horas × tarifa(kWh)
//! * receita líquida     = receita bruta − taxas − custos de operação
//! * resultado           = receita líquida − custo de energia

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalcInput {
    /// Hashrate em H/s.
    pub hashrate_hs: f64,
    pub network_difficulty: f64,
    /// Recompensa média por bloco, na moeda minerada.
    pub block_reward: f64,
    /// Cotação da moeda na moeda de referência. `None` = sem cotação (resultado só em moeda minerada).
    pub coin_price: Option<f64>,
    pub pool_fee_percent: f64,
    pub miner_fee_percent: f64,
    /// Outros custos de operação por dia (moeda de referência).
    #[serde(default)]
    pub other_costs_per_day: f64,
    pub watts: f64,
    pub tariff_per_kwh: f64,
    pub hours_per_day: f64,
    /// Investimento opcional em equipamento, para estimar o retorno.
    #[serde(default)]
    pub hardware_cost: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CalcResult {
    pub coin_per_day_gross: f64,
    pub coin_per_day_net_of_fees: f64,
    pub revenue_gross_day: Option<f64>,
    pub pool_fees_day: Option<f64>,
    pub miner_fees_day: Option<f64>,
    pub operating_costs_day: f64,
    pub energy_kwh_day: f64,
    pub energy_cost_day: f64,
    pub energy_cost_week: f64,
    pub energy_cost_month: f64,
    pub net_revenue_day: Option<f64>,
    pub result_day: Option<f64>,
    pub result_30d: Option<f64>,
    pub result_90d: Option<f64>,
    /// Tarifa de energia em que o resultado diário fica zero.
    pub breakeven_tariff: Option<f64>,
    /// Cotação da moeda em que o resultado diário fica zero.
    pub breakeven_coin_price: Option<f64>,
    /// Dias para recuperar o investimento informado (se o resultado for positivo).
    pub payback_days: Option<f64>,
    pub notes: Vec<String>,
}

pub fn calculate(i: &CalcInput) -> Result<CalcResult, String> {
    for (v, n) in [
        (i.hashrate_hs, "hashrate"),
        (i.watts, "potência"),
        (i.tariff_per_kwh, "tarifa"),
        (i.pool_fee_percent, "taxa da pool"),
        (i.miner_fee_percent, "taxa do minerador"),
        (i.other_costs_per_day, "custos de operação"),
    ] {
        if !v.is_finite() || v < 0.0 {
            return Err(format!("Valor inválido para {n}."));
        }
    }
    if !(0.0..=24.0).contains(&i.hours_per_day) {
        return Err("Horas por dia devem estar entre 0 e 24.".into());
    }
    if i.network_difficulty <= 0.0 || i.block_reward <= 0.0 {
        return Err("Dados de rede indisponíveis (dificuldade/recompensa). Atualize os dados de mercado.".into());
    }
    if i.pool_fee_percent + i.miner_fee_percent >= 100.0 {
        return Err("Soma das taxas deve ser menor que 100%.".into());
    }

    let secs = i.hours_per_day * 3600.0;
    let coin_gross = i.hashrate_hs * secs / i.network_difficulty * i.block_reward;
    let fee_frac = (i.pool_fee_percent + i.miner_fee_percent) / 100.0;
    let coin_net = coin_gross * (1.0 - fee_frac);

    let energy_kwh = i.watts / 1000.0 * i.hours_per_day;
    let energy_cost = energy_kwh * i.tariff_per_kwh;

    let mut notes = vec![
        "Estimativa baseada na dificuldade atual da rede; ela muda continuamente.".to_string(),
        "Em pool, o valor real depende da sorte da pool, das regras de pagamento e do pagamento mínimo.".to_string(),
        "Nenhuma rentabilidade é garantida.".to_string(),
    ];

    let (rev, pool_fee, miner_fee, net, result, be_price) = match i.coin_price {
        Some(p) if p > 0.0 => {
            let rev = coin_gross * p;
            let pf = rev * i.pool_fee_percent / 100.0;
            let mf = rev * i.miner_fee_percent / 100.0;
            let net = rev - pf - mf - i.other_costs_per_day;
            let result = net - energy_cost;
            let be_price = if coin_net > 0.0 { Some((energy_cost + i.other_costs_per_day) / coin_net) } else { None };
            (Some(rev), Some(pf), Some(mf), Some(net), Some(result), be_price)
        }
        _ => {
            notes.push("Cotação indisponível: valores financeiros não puderam ser calculados.".into());
            (None, None, None, None, None, None)
        }
    };

    let breakeven_tariff = match net {
        Some(n) if energy_kwh > 0.0 => Some((n / energy_kwh).max(0.0)),
        _ => None,
    };
    let payback_days = match (i.hardware_cost, result) {
        (Some(c), Some(r)) if c > 0.0 && r > 0.0 => Some(c / r),
        (Some(c), Some(_)) if c > 0.0 => {
            notes.push("Com o resultado diário atual, o investimento não se paga.".into());
            None
        }
        _ => None,
    };
    if let Some(r) = result {
        if r < 0.0 {
            notes.push("Resultado negativo: o custo de energia supera a receita estimada.".into());
        }
    }

    Ok(CalcResult {
        coin_per_day_gross: coin_gross,
        coin_per_day_net_of_fees: coin_net,
        revenue_gross_day: rev,
        pool_fees_day: pool_fee,
        miner_fees_day: miner_fee,
        operating_costs_day: i.other_costs_per_day,
        energy_kwh_day: energy_kwh,
        energy_cost_day: energy_cost,
        energy_cost_week: energy_cost * 7.0,
        energy_cost_month: energy_cost * 30.0,
        net_revenue_day: net,
        result_day: result,
        result_30d: result.map(|r| r * 30.0),
        result_90d: result.map(|r| r * 90.0),
        breakeven_tariff,
        breakeven_coin_price: be_price,
        payback_days,
        notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> CalcInput {
        CalcInput {
            hashrate_hs: 1000.0,
            network_difficulty: 120_000_000_000.0, // ~1 GH/s de rede com bloco de 120 s
            block_reward: 0.6,
            coin_price: Some(2000.0),
            pool_fee_percent: 0.6,
            miner_fee_percent: 1.0,
            other_costs_per_day: 0.0,
            watts: 65.0,
            tariff_per_kwh: 0.90,
            hours_per_day: 24.0,
            hardware_cost: None,
        }
    }

    #[test]
    fn energy_formula_matches_spec() {
        let r = calculate(&base()).unwrap();
        // 65 W / 1000 × 24 h × 0,90 = 1,404
        assert!((r.energy_cost_day - 1.404).abs() < 1e-9);
        assert!((r.energy_cost_month - 42.12).abs() < 1e-9);
        assert!((r.energy_kwh_day - 1.56).abs() < 1e-9);
    }

    #[test]
    fn revenue_formula() {
        let r = calculate(&base()).unwrap();
        // 1000 × 86400 / 1,2e11 × 0,6 = 0,000432 XMR/dia
        assert!((r.coin_per_day_gross - 0.000432).abs() < 1e-12);
        let rev = r.revenue_gross_day.unwrap();
        assert!((rev - 0.864).abs() < 1e-9);
        let net = r.net_revenue_day.unwrap();
        assert!((net - (0.864 * (1.0 - 0.016))).abs() < 1e-9);
        let res = r.result_day.unwrap();
        assert!((res - (net - 1.404)).abs() < 1e-9);
        assert!((r.result_30d.unwrap() - res * 30.0).abs() < 1e-9);
        assert!(res < 0.0);
        assert!(r.notes.iter().any(|n| n.contains("negativo")));
    }

    #[test]
    fn breakeven_tariff_zeroes_result() {
        let r = calculate(&base()).unwrap();
        let mut i = base();
        i.tariff_per_kwh = r.breakeven_tariff.unwrap();
        let r2 = calculate(&i).unwrap();
        assert!(r2.result_day.unwrap().abs() < 1e-9);
    }

    #[test]
    fn breakeven_price_zeroes_result() {
        let r = calculate(&base()).unwrap();
        let mut i = base();
        i.coin_price = r.breakeven_coin_price;
        assert!(calculate(&i).unwrap().result_day.unwrap().abs() < 1e-9);
    }

    #[test]
    fn hours_scale_linearly() {
        let mut i = base();
        i.hours_per_day = 12.0;
        let half = calculate(&i).unwrap();
        let full = calculate(&base()).unwrap();
        assert!((half.coin_per_day_gross * 2.0 - full.coin_per_day_gross).abs() < 1e-15);
    }

    #[test]
    fn no_price_means_no_money_values() {
        let mut i = base();
        i.coin_price = None;
        let r = calculate(&i).unwrap();
        assert!(r.result_day.is_none());
        assert!(r.coin_per_day_gross > 0.0);
    }

    #[test]
    fn invalid_inputs_rejected() {
        let mut i = base();
        i.network_difficulty = 0.0;
        assert!(calculate(&i).is_err());
        let mut i = base();
        i.watts = -1.0;
        assert!(calculate(&i).is_err());
        let mut i = base();
        i.hours_per_day = 25.0;
        assert!(calculate(&i).is_err());
    }

    #[test]
    fn payback_only_when_positive() {
        let mut i = base();
        i.tariff_per_kwh = 0.0;
        i.hardware_cost = Some(100.0);
        let r = calculate(&i).unwrap();
        assert!(r.payback_days.unwrap() > 0.0);
    }
}
