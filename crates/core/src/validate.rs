//! Validação de entradas do usuário e de dados externos.
//!
//! Tudo que chega a um processo minerador passa por aqui. Os valores são
//! gravados em um arquivo de configuração JSON (serializado, nunca
//! concatenado em linha de comando), mas mesmo assim restringimos os
//! caracteres aceitos para evitar surpresas.

use crate::error::{CoreError, CoreResult};

/// Nome de host DNS ou IPv4/IPv6 literal.
pub fn hostname(h: &str) -> CoreResult<()> {
    let h = h.trim();
    if h.is_empty() || h.len() > 253 {
        return Err(CoreError::Invalid("endereço do servidor vazio ou longo demais".into()));
    }
    if h.parse::<std::net::IpAddr>().is_ok() {
        return Ok(());
    }
    for label in h.split('.') {
        if label.is_empty()
            || label.len() > 63
            || label.starts_with('-')
            || label.ends_with('-')
            || !label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        {
            return Err(CoreError::Invalid(format!("endereço de servidor inválido: '{h}'")));
        }
    }
    Ok(())
}

pub fn port(p: u32) -> CoreResult<u16> {
    if p == 0 || p > 65535 {
        return Err(CoreError::Invalid(format!("porta inválida: {p}")));
    }
    Ok(p as u16)
}

/// Nome do equipamento (worker). Letras, números, '-', '_' e '.' (até 32).
pub fn worker_name(w: &str) -> CoreResult<()> {
    if w.is_empty() || w.len() > 32 || !w.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)) {
        return Err(CoreError::Invalid(
            "nome do equipamento deve ter até 32 caracteres: letras, números, '-', '_' ou '.'".into(),
        ));
    }
    Ok(())
}

/// Senha/identificador de worker da pool (campo "pass" do stratum).
pub fn pool_password(p: &str) -> CoreResult<()> {
    if p.len() > 64 || p.chars().any(|c| c.is_control()) {
        return Err(CoreError::Invalid("senha do worker inválida (máx. 64 caracteres, sem controle)".into()));
    }
    Ok(())
}

/// Rótulos de exibição (nome de carteira, nome de pool personalizada).
pub fn label(s: &str) -> CoreResult<String> {
    let t = s.trim();
    if t.is_empty() || t.chars().count() > 60 || t.chars().any(|c| c.is_control()) {
        return Err(CoreError::Invalid("nome deve ter entre 1 e 60 caracteres".into()));
    }
    Ok(t.to_string())
}

pub fn percent(v: f64, what: &str) -> CoreResult<f64> {
    if !(0.0..=100.0).contains(&v) || v.is_nan() {
        return Err(CoreError::Invalid(format!("{what} deve estar entre 0 e 100")));
    }
    Ok(v)
}

pub fn non_negative(v: f64, what: &str) -> CoreResult<f64> {
    if v < 0.0 || !v.is_finite() {
        return Err(CoreError::Invalid(format!("{what} não pode ser negativo")));
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hostnames() {
        assert!(hostname("pool.supportxmr.com").is_ok());
        assert!(hostname("127.0.0.1").is_ok());
        assert!(hostname("::1").is_ok());
        assert!(hostname("pool;calc.exe").is_err());
        assert!(hostname("a b").is_err());
        assert!(hostname("-bad.com").is_err());
        assert!(hostname("").is_err());
    }
    #[test]
    fn workers() {
        assert!(worker_name("notebook-sala_1").is_ok());
        assert!(worker_name("x\"; --config").is_err());
        assert!(worker_name("").is_err());
    }
    #[test]
    fn numbers() {
        assert!(port(0).is_err());
        assert_eq!(port(3333).unwrap(), 3333);
        assert!(percent(101.0, "x").is_err());
        assert!(non_negative(-1.0, "x").is_err());
    }
}
