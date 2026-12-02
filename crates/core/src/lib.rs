//! Núcleo compartilhado do CryptoMiner Hub.
//!
//! Contém os modelos de domínio que não dependem de sistema operacional:
//! catálogo extensível (moedas, pools, mineradores), validação de carteiras,
//! validação de entradas e configurações do aplicativo.

pub mod catalog;
pub mod error;
pub mod profile;
pub mod settings;
pub mod validate;
pub mod wallet;

pub use error::{CoreError, CoreResult};
