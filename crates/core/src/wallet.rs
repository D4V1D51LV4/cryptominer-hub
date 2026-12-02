//! Validação de endereços públicos de carteira.
//!
//! O aplicativo NUNCA solicita nem armazena frase-semente ou chave privada.
//! Apenas o endereço público de recebimento é usado.
//!
//! Monero: Base58 próprio do Monero (blocos de 8 bytes → 11 caracteres),
//! prefixo de rede em varint e checksum Keccak-256 (4 bytes).

use serde::{Deserialize, Serialize};
use tiny_keccak::{Hasher, Keccak};

const ALPHABET: &[u8; 58] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
const ENCODED_BLOCK_SIZES: [usize; 9] = [0, 2, 3, 5, 6, 7, 9, 10, 11];
const FULL_BLOCK: usize = 8;
const FULL_ENCODED: usize = 11;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum MoneroNetwork {
    Mainnet,
    Testnet,
    Stagenet,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum MoneroAddressKind {
    Standard,
    Integrated,
    Subaddress,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddressCheck {
    pub valid: bool,
    pub coin: String,
    pub network: Option<String>,
    pub kind: Option<String>,
    /// Mensagem simples em português para o usuário.
    pub message: String,
    pub warnings: Vec<String>,
}

fn keccak256(data: &[u8]) -> [u8; 32] {
    let mut k = Keccak::v256();
    let mut out = [0u8; 32];
    k.update(data);
    k.finalize(&mut out);
    out
}

fn decode_block(block: &[u8], out_len: usize) -> Option<Vec<u8>> {
    let mut num: u128 = 0;
    for &c in block {
        let d = ALPHABET.iter().position(|&a| a == c)? as u128;
        num = num.checked_mul(58)?.checked_add(d)?;
    }
    if out_len < 16 && num >= (1u128 << (8 * out_len)) {
        return None;
    }
    let bytes = num.to_be_bytes();
    Some(bytes[16 - out_len..].to_vec())
}

pub fn monero_base58_decode(s: &str) -> Option<Vec<u8>> {
    let b = s.as_bytes();
    let full = b.len() / FULL_ENCODED;
    let rest = b.len() % FULL_ENCODED;
    let last_len = ENCODED_BLOCK_SIZES.iter().position(|&x| x == rest)?;
    let mut out = Vec::with_capacity(full * FULL_BLOCK + last_len);
    for i in 0..full {
        out.extend(decode_block(&b[i * FULL_ENCODED..(i + 1) * FULL_ENCODED], FULL_BLOCK)?);
    }
    if rest > 0 {
        out.extend(decode_block(&b[full * FULL_ENCODED..], last_len)?);
    }
    Some(out)
}

fn encode_block(block: &[u8]) -> Vec<u8> {
    let mut num: u128 = 0;
    for &x in block {
        num = (num << 8) | x as u128;
    }
    let size = ENCODED_BLOCK_SIZES[block.len()];
    let mut out = vec![ALPHABET[0]; size];
    let mut i = size;
    while num > 0 {
        i -= 1;
        out[i] = ALPHABET[(num % 58) as usize];
        num /= 58;
    }
    out
}

pub fn monero_base58_encode(data: &[u8]) -> String {
    let mut out = Vec::new();
    for chunk in data.chunks(FULL_BLOCK) {
        out.extend(encode_block(chunk));
    }
    String::from_utf8(out).expect("alfabeto ASCII")
}

/// Valida um endereço Monero (formato, rede e checksum).
pub fn check_monero(address: &str) -> AddressCheck {
    let addr = address.trim();
    let fail = |msg: &str| AddressCheck {
        valid: false,
        coin: "XMR".into(),
        network: None,
        kind: None,
        message: msg.to_string(),
        warnings: vec![],
    };
    if addr.len() != 95 && addr.len() != 106 {
        return fail("Endereço Monero deve ter 95 caracteres (ou 106, se integrado). Copie e cole o endereço completo.");
    }
    let Some(raw) = monero_base58_decode(addr) else {
        return fail("O endereço contém caracteres que não pertencem a um endereço Monero.");
    };
    if raw.len() < 5 {
        return fail("Endereço curto demais.");
    }
    let (body, checksum) = raw.split_at(raw.len() - 4);
    if &keccak256(body)[..4] != checksum {
        return fail("O código de verificação do endereço não confere. Provavelmente há um erro de digitação.");
    }
    let tag = body[0];
    let (network, kind) = match tag {
        18 => (MoneroNetwork::Mainnet, MoneroAddressKind::Standard),
        19 => (MoneroNetwork::Mainnet, MoneroAddressKind::Integrated),
        42 => (MoneroNetwork::Mainnet, MoneroAddressKind::Subaddress),
        53 => (MoneroNetwork::Testnet, MoneroAddressKind::Standard),
        54 => (MoneroNetwork::Testnet, MoneroAddressKind::Integrated),
        63 => (MoneroNetwork::Testnet, MoneroAddressKind::Subaddress),
        24 => (MoneroNetwork::Stagenet, MoneroAddressKind::Standard),
        25 => (MoneroNetwork::Stagenet, MoneroAddressKind::Integrated),
        36 => (MoneroNetwork::Stagenet, MoneroAddressKind::Subaddress),
        _ => return fail("Prefixo de rede desconhecido: este não parece ser um endereço Monero."),
    };
    let expected_len = if kind == MoneroAddressKind::Integrated { 1 + 64 + 8 } else { 1 + 64 };
    if body.len() != expected_len {
        return fail("Tamanho interno do endereço incorreto.");
    }
    let mut warnings = vec![];
    let valid = network == MoneroNetwork::Mainnet;
    let message = if valid {
        "Endereço Monero válido (rede principal).".to_string()
    } else {
        "Endereço de rede de TESTE: pools reais não pagam nesse endereço. Use um endereço da rede principal.".to_string()
    };
    if kind == MoneroAddressKind::Integrated {
        warnings.push("Endereços integrados (com Payment ID) geralmente NÃO são aceitos por pools. Prefira o endereço principal ou um subendereço.".into());
    }
    if kind == MoneroAddressKind::Subaddress {
        warnings.push("Subendereço: algumas pools não aceitam. Confira na página da pool.".into());
    }
    AddressCheck {
        valid,
        coin: "XMR".into(),
        network: Some(format!("{network:?}").to_lowercase()),
        kind: Some(format!("{kind:?}").to_lowercase()),
        message,
        warnings,
    }
}

/// Validação genérica por formato declarado no catálogo.
pub fn check_address(format: &str, address: &str) -> AddressCheck {
    match format {
        "monero" => check_monero(address),
        other => AddressCheck {
            valid: false,
            coin: other.to_string(),
            network: None,
            kind: None,
            message: format!("Validação para o formato '{other}' ainda não implementada; o endereço não pode ser usado."),
            warnings: vec![],
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_address(tag: u8, payload_len: usize) -> String {
        let mut body = vec![tag];
        body.extend((0..payload_len).map(|i| (i * 7 + 3) as u8));
        let ck = keccak256(&body);
        body.extend_from_slice(&ck[..4]);
        monero_base58_encode(&body)
    }

    #[test]
    fn roundtrip_base58() {
        let data: Vec<u8> = (0..69u8).collect();
        let enc = monero_base58_encode(&data);
        assert_eq!(monero_base58_decode(&enc).unwrap(), data);
    }

    #[test]
    fn synthetic_standard_mainnet_is_valid() {
        let a = make_address(18, 64);
        assert_eq!(a.len(), 95);
        assert!(a.starts_with('4'));
        let r = check_monero(&a);
        assert!(r.valid, "{}", r.message);
        assert_eq!(r.kind.as_deref(), Some("standard"));
    }

    #[test]
    fn subaddress_starts_with_8() {
        let a = make_address(42, 64);
        assert!(a.starts_with('8'));
        let r = check_monero(&a);
        assert!(r.valid);
        assert!(!r.warnings.is_empty());
    }

    #[test]
    fn integrated_has_warning() {
        let a = make_address(19, 72);
        assert_eq!(a.len(), 106);
        let r = check_monero(&a);
        assert!(r.valid);
        assert!(r.warnings.iter().any(|w| w.contains("integrados")));
    }

    #[test]
    fn testnet_rejected() {
        let a = make_address(53, 64);
        assert!(!check_monero(&a).valid);
    }

    #[test]
    fn real_public_address_is_valid() {
        // Endereço público de doações do projeto Monero (General Fund), usado só em teste.
        let a = "888tNkZrPN6JsEgekjMnABU4TBzc2Dt29EPAvkRxbANsAnjyPbb3iQ1YBRk1UXcdRsiKc9dhwMVgN5S9cQUiyoogDavup3H";
        let r = check_monero(a);
        assert!(r.valid, "{}", r.message);
        assert_eq!(r.kind.as_deref(), Some("subaddress"));
    }

    #[test]
    fn typo_detected() {
        let mut a = make_address(18, 64).into_bytes();
        a[50] = if a[50] == b'A' { b'B' } else { b'A' };
        let r = check_monero(&String::from_utf8(a).unwrap());
        assert!(!r.valid);
    }

    #[test]
    fn garbage_rejected() {
        assert!(!check_monero("bc1qxyz").valid);
        assert!(!check_monero(&"0".repeat(95)).valid);
    }
}
