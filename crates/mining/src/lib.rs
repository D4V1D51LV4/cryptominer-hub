//! Integração com softwares mineradores legítimos.
//!
//! * `installer` – download somente do repositório oficial, verificação SHA-256, registro de origem/licença.
//! * `xmrig`     – geração de configuração controlada e cliente da API HTTP do XMRig.
//! * `process`   – execução sem shell, com argumentos fixos e encerramento garantido.
//! * `manager`   – máquina de estados, supervisão, proteção térmica/bateria, eventos.
//! * `pool_api`  – estatísticas e pagamentos informados pela pool.
//! * `bench`     – medição de desempenho offline (sem pool).

pub mod bench;
pub mod installer;
pub mod manager;
pub mod pool_api;
pub mod process;
pub mod xmrig;

pub use manager::{MinerEvent, MinerManager, MinerStats, MiningSnapshot, MiningState, PauseReason, StartRequest};

#[derive(Debug, thiserror::Error)]
pub enum MiningError {
    #[error("{0}")]
    Msg(String),
    #[error("E/S: {0}")]
    Io(#[from] std::io::Error),
    #[error("HTTP: {0}")]
    Http(#[from] reqwest::Error),
}
pub type MResult<T> = Result<T, MiningError>;

pub(crate) fn err<T>(m: impl Into<String>) -> MResult<T> {
    Err(MiningError::Msg(m.into()))
}

/// Mensagem amigável para bloqueio do antivírus. O aplicativo NUNCA desativa
/// o antivírus nem cria exceções: a decisão é sempre do usuário.
pub const ANTIVIRUS_BLOCK_MSG: &str = "O antivírus do sistema bloqueou o minerador (classificado como 'aplicativo potencialmente indesejado', o que é comum para mineradores legítimos). \
O CryptoMiner Hub não desativa nem contorna o antivírus. Se você confia no XMRig oficial (o arquivo foi conferido por SHA-256), \
você mesmo pode permitir em: Segurança do Windows > Proteção contra vírus e ameaças > Histórico de proteção > item bloqueado > Ações > Permitir no dispositivo. \
Depois, tente instalar novamente.";

/// O executável sumiu durante/depois da execução (tipicamente removido pelo antivírus).
pub const ANTIVIRUS_REMOVED_MSG: &str = "O minerador foi encerrado e o arquivo xmrig.exe foi apagado, quase certamente pelo antivírus (o Windows Defender às vezes detecta o XMRig com outro nome, como 'Trojan:Win64/HashvaultMiner.A', mesmo depois de você liberar uma vez). \
A mineração parou e o aplicativo não tentará reiniciar. O CryptoMiner Hub não desativa nem contorna o antivírus. Se você confia no XMRig oficial: Segurança do Windows > Proteção contra vírus e ameaças > Histórico de proteção > item mais recente do XMRig > Ações > Permitir no dispositivo. \
Depois, vá em Mineração > Mineradores instalados e instale o minerador novamente.";

impl MiningError {
    pub fn is_antivirus_block(e: &std::io::Error) -> bool {
        // ERROR_VIRUS_INFECTED (225) e ERROR_VIRUS_DELETED (226) no Windows.
        matches!(e.raw_os_error(), Some(225) | Some(226))
    }
}

pub(crate) fn friendly(e: MiningError) -> MiningError {
    match &e {
        MiningError::Io(io) if MiningError::is_antivirus_block(io) => MiningError::Msg(ANTIVIRUS_BLOCK_MSG.into()),
        _ => e,
    }
}
