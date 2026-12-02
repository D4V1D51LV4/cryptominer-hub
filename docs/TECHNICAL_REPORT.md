# Relatório técnico — CryptoMiner Hub 1.0.0

Data: 2026-12-02 · Ambiente de desenvolvimento: Windows 11 Home (26300), Intel Core i5-1135G7 (4C/8T, AES, AVX-512), 7,7 GB RAM, Intel Iris Xe.

## 1. Arquitetura
```
┌──────────── CryptoMiner Hub Desktop (Tauri 2) ─────────────┐        ┌── CryptoMiner Hub Mobile ──┐
│ React + TypeScript (12 telas, assistente, i18n pt/en/es)   │        │ Kotlin + Compose + M3       │
│            │ IPC Tauri (comandos validados)                │  HTTPS │ OkHttp + pinning SHA-256    │
│ Núcleo Rust:                                               │◄──────►│ WebSocket, WorkManager      │
│  core · hardware · storage(SQLite) · mining · security ·   │  WSS   │ Keystore (AES-GCM)          │
│  profitability · communication(axum/rustls) · telemetry    │        └─────────────────────────────┘
│            │ processo filho sem shell, Job Object          │
│        XMRig oficial (API HTTP 127.0.0.1 + token)          │──► Pool (stratum TCP/TLS)
└────────────────────────────────────────────────────────────┘──► APIs: CoinGecko, Kraken, Frankfurter, SupportXMR, MoneroOcean, GitHub
```

## 2. Funcionalidades implementadas (com evidência)
| Requisito | Situação | Evidência |
|---|---|---|
| Detecção de CPU/GPU/RAM/SO/bateria | Implementado | teste `detects_real_machine` nesta máquina; capturas `hardware.png`, `wizard-2-analise.png` |
| Temperatura | Implementado com limitação | Windows desta máquina não expõe sensor → exibido "indisponível" e aviso de que a proteção térmica não age |
| Catálogo extensível e compatibilidade | Implementado | 4 testes `catalog::*`, 4 testes `compat::*` |
| Validação de carteira Monero (Base58 + Keccak + rede) | Implementado | 8 testes, incluindo endereço público real |
| Pools (5 no catálogo, cadastro manual, teste de conexão) | Implementado | conexão TCP real a SupportXMR/MoneroOcean/HashVault verificada em 2026-12-01 |
| Instalação verificada do XMRig | Implementado e testado | 1ª tentativa: Windows Defender classificou o pacote oficial como `Trojan:Win64/HashvaultMiner!rfn` (erro 225) — o app explicou e não contornou. Após o usuário liberar manualmente: download oficial, SHA-256 do pacote e do executável (SHA256SUMS interno `b4cb89df…b435c`) conferidos; verificação de atualização no GitHub: 6.27.0 é a mais recente |
| Supervisão do minerador (iniciar, pausar, retomar, encerrar, reiniciar, falha, reinício limitado, não reiniciar após parada do usuário, integridade) | Implementado | 4 testes com minerador SIMULADO (`manager_simulated.rs`) |
| Mineração REAL com XMRig e estatísticas reais | **Implementado e comprovado** | 2026-12-02 18:39–18:41: XMRig 6.27.0 via `MinerManager`, SupportXMR `pool.supportxmr.com:3333`, carteira do usuário, perfil Econômico (2 threads). Estado "Minerando", hashrate real 9 → 536 H/s lido da API, **1 share aceita / 0 rejeitadas** (diff 75000). API da pool confirmou: `validShares: 1, invalidShares: 0, totalHashes: 75000`. Encerramento pelo app sem processo remanescente |
| Benchmark offline | Implementado e testado | **705,6 H/s** (perfil Equilibrado, 8 amostras em 45 s, sem pool) |
| Calculadora (10 saídas, BRL/USD/EUR/XMR, fontes, cache, indisponibilidade) | Implementado | 8 testes de fórmulas; dados reais exibidos em `calculator.png`; teste `live_snapshot_and_cache` contra APIs reais |
| Histórico SQLite com migrações, gráficos, CSV/XLSX/PDF | Implementado | testes de storage e telemetry; PDF gerado pela interface (jsPDF) |
| Proteções: bateria, temperatura, limites de CPU, perfis | Implementado | testes `thermal_*`, `profile::*`; padrões seguros testados |
| Serviço REST/WS, pareamento QR, sessões, revogação, limite de tentativas | Implementado | 3 testes TLS reais (Rust) + teste de interoperabilidade Kotlin ↔ servidor Rust real |
| App Android (painel, controles com confirmação, perfis, gráficos, histórico, notificações, reconexão, revogação) | Implementado | APK release instalado e aberto no emulador Android 16 (API 36) sem falhas; 6 testes JVM |
| Pareamento com câmera em celular físico | **Não testado** | nenhum aparelho conectado durante o desenvolvimento |
| Instaladores Windows (.exe NSIS e .msi) | Gerados e testados | instalação silenciosa, atalho no menu Iniciar, abertura, navegação das 12 telas e desinstalação verificadas |
| Linux AppImage/DEB | **Não gerados localmente** | não há Linux/WSL nesta máquina; script e workflow de CI prontos |
| macOS | Não implementado/testado | catálogo já contém builds macOS do XMRig |

## 3. Mineradores e moedas
- **XMRig 6.27.0** (GPL-3.0) — CPU, RandomX. Taxa de doação 1% (mínimo dos binários oficiais).
- **Monero (XMR)** — perfil validado (CPU). **Bitcoin** — apenas "monitoramento ASIC" (não minerável em PC). Nenhuma moeda sem PoW é listada como minerável.

## 4. Testes executados
Resultado consolidado em `releases/test-results.txt` (gerado por `scripts/test.ps1`).
| Conjunto | Testes | Resultado |
|---|---|---|
| Rust — núcleo (catálogo, carteira, validação, perfis, configurações) | 19 | aprovados |
| Rust — hardware (máquina real + compatibilidade) | 6 | aprovados |
| Rust — banco SQLite (migrações, carteiras, sessões, dispositivos) | 4 | aprovados |
| Rust — segurança (tokens, hash, Credential Manager real, TLS) | 4 | aprovados |
| Rust — calculadora + APIs reais de mercado/rede | 10 | aprovados |
| Rust — mineração (instalador, config XMRig, API, máscara) | 8 | aprovados |
| Rust — gerenciador com minerador SIMULADO (ciclo completo, falha + reinício, parada do usuário, executável adulterado) | 4 | aprovados |
| Rust — laço de telemetria | 1 | aprovado |
| Rust — serviço remoto TLS (pareamento, sessão, comando, revogação, força bruta) | 3 | aprovados |
| Rust — relatórios CSV/XLSX | 2 | aprovados |
| Rust — XMRig REAL (download+SHA-256+benchmark; mineração com carteira do usuário) | 2 | aprovados (executados com `--ignored` após liberação no antivírus) |
| Interface (Vitest) + verificação TypeScript | 5 | aprovados |
| Android JVM (QR, JSON, pinning aceito/recusado, erros) | 5 | aprovados |
| Android ↔ servidor Rust real (interoperabilidade) | 1 | aprovado |
| Manuais: instalação NSIS silenciosa, abertura, 12 telas via WebView2/CDP, desinstalação | — | aprovados |
| Manual: APK release instalado e aberto no emulador Android 16 | — | aprovado (sem falhas no logcat) |

## 5. Limitações
1. Antivírus (Windows Defender) bloqueia o XMRig oficial por padrão; o usuário precisa liberá-lo manualmente. Huge pages e MSR exigem administrador (desempenho um pouco menor sem eles).
2. O teste de mineração real durou ~90 s; não houve ainda pagamento da pool (mínimo 0,3 XMR), portanto a tela "registrado pela pool" foi validada com share/hashes, não com pagamento.
3. Temperatura de CPU não legível no Windows sem sensor exposto (LibreHardwareMonitor resolve).
4. Pacotes Linux e macOS não gerados/testados localmente.
5. Pareamento por câmera não testado em celular físico; notificações em segundo plano limitadas a 15 min pelo Android.
6. Sem assinatura Authenticode nos instaladores Windows; sem servidor de atualização automática do aplicativo.
7. Assinatura PGP do XMRig (`SHA256SUMS.sig`) não verificada (hash fixado + SHA256SUMS + digest do GitHub).
8. Perfis de GPU e ASIC: somente arquitetura/detecção.
9. Tradução en/es parcial (navegação e rótulos principais).
10. Para leitura de cotação usa-se a API pública da CoinGecko (sujeita a limites de uso); em falha usa Kraken + Frankfurter e, por fim, o cache.

## 6. Instruções de compilação
Veja [INSTALLATION.md](INSTALLATION.md#compilação-desenvolvedores).

## 7. Hashes SHA-256 dos arquivos distribuídos
| Arquivo | Tamanho | SHA-256 |
|---|---|---|
| CRYPTOMINER-HUB-ANDROID.aab | 3.68 MB | `be54e8a66b7ca408cb04c6d817671686a5a2ce481f6a695a0704899cc2e7c2a4` |
| CRYPTOMINER-HUB-ANDROID.apk | 2.8 MB | `ff1710184a08c429629eafba9cddcfb5748e4fbf41e902ca6ddb8b4a8013cf52` |
| CRYPTOMINER-HUB-ANDROID-debug.apk | 66.54 MB | `68c5ba0a3ed26f12ed95e20bd95f7acf60b87be2de7912106c872f405d260964` |
| CRYPTOMINER-HUB-WINDOWS-x64.msi | 5.95 MB | `ddae9ef389c27edb6bbfb07ba730f9cb3da1acc0e038c01e178a4f9ccdc01578` |
| CRYPTOMINER-HUB-WINDOWS-x64-SETUP.exe | 4.44 MB | `e10cf44dc256e3d5efd0b890af14e74ad438e0b0ecb9c49a39ccc1c945902cd2` |

Certificado de assinatura do APK (SHA-256): `4b12d710c0476d0723a2ae4d23d487eff069b98c0be752b5178149a7c29f5e09`

O hash do ZIP do código-fonte e dos PDFs está em `releases/SHA256SUMS.txt` (não podem constar dentro do próprio relatório).
