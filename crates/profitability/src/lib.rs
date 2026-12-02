//! Calculadora de rentabilidade e dados de mercado/rede.
//!
//! Todas as saídas são ESTIMATIVAS. Nenhum valor aqui representa pagamento.

pub mod calc;
pub mod market;

pub use calc::{calculate, CalcInput, CalcResult};
pub use market::{DataPoint, MarketService, MarketSnapshot, NetworkData, PriceData};
