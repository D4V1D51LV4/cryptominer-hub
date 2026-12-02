# Política de segurança

## Relatar vulnerabilidades
Envie um relato privado aos mantenedores (não abra issue pública) com passos para reproduzir.

## Garantias de projeto
| Tema | Implementação | Onde |
|---|---|---|
| Sem frase-semente/chave privada | Só endereço público, validado (Base58 Monero + checksum Keccak) | `crates/core/src/wallet.rs` |
| Downloads verificados | URL montada do repositório oficial do catálogo; SHA-256 fixado; SHA256SUMS + digest do GitHub em atualizações; só o executável é extraído | `crates/mining/src/installer.rs` |
| Integridade antes de executar | Hash do executável conferido a cada início | `crates/mining/src/manager.rs` |
| Sem comandos arbitrários | `Command` sem shell, argumentos fixos (`--config <arquivo>`); configuração serializada em JSON; validação de host/porta/worker | `crates/mining/src/xmrig.rs`, `crates/core/src/validate.rs` |
| Processos filhos | Job Object KILL_ON_JOB_CLOSE (Windows) / PR_SET_PDEATHSIG (Linux); fechar o app encerra o minerador | `crates/mining/src/process.rs` |
| Nada escondido | Processo visível, nome/versão/PID/caminho na tela, sem modo background do XMRig, nunca desativa antivírus | — |
| API local do minerador | Somente 127.0.0.1, porta aleatória, token aleatório por execução | `crates/mining/src/xmrig.rs` |
| Acesso remoto | Desligado por padrão; TLS autoassinado com pinning; pareamento de uso único (5 min) + confirmação humana; tokens guardados só como hash; sessão de 1 h; revogação imediata (REST e WebSocket); limite de tentativas; sem UPnP/portas no roteador | `crates/communication` |
| Segredos | Chave TLS no Windows Credential Manager / Secret Service / Keychain; token do celular cifrado com Android Keystore (AES-GCM) e excluído de backups | `crates/security`, `apps/android/.../SecureStore.kt` |
| Relatórios | Neutralização de fórmulas em CSV | `crates/telemetry` |
| Inicialização automática | Opcional, desligada, nunca inicia mineração sozinha | `apps/desktop/src-tauri` |

## Limitações conhecidas
- A assinatura PGP (`SHA256SUMS.sig`) do XMRig ainda não é verificada; a confiança vem do hash fixado no catálogo e da dupla checagem SHA256SUMS + GitHub.
- Os instaladores desktop não têm assinatura de código (Authenticode) — o Windows SmartScreen pode alertar.
- Atualização automática do próprio aplicativo depende de um servidor de releases e chave de assinatura do publicador (não incluídos).
