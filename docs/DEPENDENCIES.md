# Dependências diretas, origem e licença

Versões exatas (incluindo transitivas) estão travadas em `Cargo.lock`, `apps/desktop/package-lock.json` e `apps/android/gradle/libs.versions.toml`.

## Software externo executado
| Componente | Versão | Licença | Origem | Verificação |
|---|---|---|---|---|
| XMRig | 6.27.0 | GPL-3.0 | github.com/xmrig/xmrig/releases | SHA-256 fixado + SHA256SUMS interno; atualizações: SHA256SUMS da release + digest da API do GitHub |
| nvidia-smi (se existir) | do driver | proprietária NVIDIA | instalado pelo driver | somente leitura de dados |

## Rust (crates.io)
| Crate | Uso | Licença |
|---|---|---|
| tauri 2, tauri-plugin-dialog/notification/autostart | aplicativo desktop | MIT/Apache-2.0 |
| tokio | assíncrono | MIT |
| serde, serde_json | serialização | MIT/Apache-2.0 |
| reqwest (rustls) | HTTP (mercado, pools, GitHub) | MIT/Apache-2.0 |
| rusqlite (SQLite embutido) | banco de dados | MIT (SQLite: domínio público) |
| sysinfo | CPU, memória, sensores | MIT |
| raw-cpuid | instruções e caches da CPU | MIT |
| wmi, winreg, windows-sys | Windows: GPU, memória, temperatura, energia, Job Objects | MIT/Apache-2.0 |
| libc | Linux: PR_SET_PDEATHSIG, sinais | MIT/Apache-2.0 |
| axum, axum-server, rustls (ring) | serviço HTTPS/WSS para o celular | MIT / MIT / Apache-2.0-ISC-MIT |
| rcgen | certificado autoassinado | MIT/Apache-2.0 |
| keyring | Credential Manager / Secret Service / Keychain | MIT/Apache-2.0 |
| sha2, hex, base64, rand, tiny-keccak | criptografia e codificação | MIT/Apache-2.0 / CC0 |
| zip, flate2, tar | extração do pacote do minerador | MIT |
| rust_xlsxwriter | exportação XLSX | MIT/Apache-2.0 |
| if-addrs, uuid, chrono, thiserror, tracing | utilitários | MIT/Apache-2.0 |

## Interface desktop (npm)
| Pacote | Uso | Licença |
|---|---|---|
| react, react-dom | interface | MIT |
| @tauri-apps/api e plugins | IPC | MIT/Apache-2.0 |
| recharts | gráficos | MIT |
| lucide-react | ícones | ISC |
| qrcode | QR Code de pareamento | MIT |
| jspdf, jspdf-autotable | relatório PDF | MIT |
| vite, typescript, vitest, marked (dev) | build, testes, documentação | MIT / Apache-2.0 |

## Android (Maven)
| Biblioteca | Versão | Licença |
|---|---|---|
| AndroidX Core/Activity/Lifecycle/WorkManager | 1.19.1 / 1.13.0 / 2.11.1 / 2.12.0 | Apache-2.0 |
| Jetpack Compose BOM + Material 3 | 2026.11.01 | Apache-2.0 |
| OkHttp | 4.12.0 | Apache-2.0 |
| ZXing Android Embedded | 4.3.0 | Apache-2.0 |
| kotlinx.serialization / coroutines | 1.13.0 / 1.11.0 | Apache-2.0 |
| JUnit, MockWebServer (teste) | 4.13.2 / 4.12.0 | EPL-1.0 / Apache-2.0 |

## Serviços externos consultados
Veja [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md).
