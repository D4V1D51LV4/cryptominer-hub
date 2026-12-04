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
| Temperatura | Implementado | Windows sozinho não expõe o sensor (aviso honesto). Com o LibreHardwareMonitor 0.9.6 + servidor web local: leitura real de 82–83 °C (CPU Package) e TjMax 100 °C → pausa automática em 85 °C |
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
| Pareamento com câmera em celular físico | **Testado** | Redmi 13C (23100RN82L, Android 15) na mesma Wi-Fi: QR Code escaneado pelo usuário, código de 6 dígitos conferido e autorização clicada no computador; aparelho registrado como "Xiaomi 23100RN82L" |
| Controle remoto real pelo celular | **Testado** | tocando no celular: Iniciar → XMRig real minerando na SupportXMR; Pausar (motivo "remote") → Retomar → Encerrar com confirmação; cada comando registrado no histórico do PC com o nome do aparelho; 1 share aceita durante o teste; após atualizar desktop e APK o pareamento continuou válido (mesmo certificado) |
| Escolha do modo de memória do RandomX | Corrigido após teste real | com 87% da RAM ocupada o modo "auto" do XMRig alocou 2,3 GB e o hashrate caiu para ~1 H/s (paginação). Agora o app decide pela RAM **livre**: < 2,4 GB → modo leve, com aviso. Resultado no mesmo PC: ~37 H/s estáveis (796 MB livres) |
| Instaladores Windows (.exe NSIS e .msi) | Gerados e testados | instalação silenciosa, atalho no menu Iniciar, abertura, navegação das 12 telas e desinstalação verificadas |
| Linux AppImage/DEB | **Não gerados localmente** | não há Linux/WSL nesta máquina; script e workflow de CI prontos |
| macOS | Não implementado/testado | catálogo já contém builds macOS do XMRig |

| Versão portátil (pendrive) | **Implementado e testado** | Montada no pendrive real (E:, NTFS): roda do próprio local, dados em `data/` no pendrive, WebView2 embutido (`runtime/webview2`), XMRig verificado pré-colocado, `config.json` com carteira/pool/perfil. Abriu com o WebView2 do pendrive, iniciou sozinha (~60–67 H/s, SupportXMR, carteira do usuário), aviso "MODO PORTÁTIL" visível, temperatura lida (83 °C), parou ao fechar. Instalador resolve o caminho do XMRig pela pasta atual (robusto a troca de letra de unidade) |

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
| Rust — mineração (instalador, config XMRig, API, máscara, modo de memória) | 9 | aprovados |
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
5. Notificações em segundo plano limitadas a 15 min pelo Android (com o app aberto são imediatas). Em notebooks com pouca RAM livre o RandomX roda no modo leve (~37 H/s neste PC contra ~500–700 H/s no modo rápido): feche programas para liberar ≥ 2,4 GB.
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
| CRYPTOMINER-HUB-ANDROID.aab | 3.68 MB | `c0e1018ca659baf7037e6fa3a4b4a88d0664abcc2659583c41dcfa40f6c71343` |
| CRYPTOMINER-HUB-ANDROID.apk | 2.8 MB | `7a46c406249ae31b0babf5be38f642fc6bd411a929c525dbfe92be8a94b2beaf` |
| CRYPTOMINER-HUB-ANDROID-debug.apk | 66.54 MB | `3708084a45f82015f530126566a8e22ef8ab97d612f47f4a39fd5e7f414960f2` |
| CRYPTOMINER-HUB-WINDOWS-x64.msi | 5.95 MB | `07a78a95cbfd3643653d476e17206c0c60d58ea1c5f5c3000f5ec7b6a5920b7b` |
| CRYPTOMINER-HUB-WINDOWS-x64-SETUP.exe | 4.45 MB | `0ac13e20e532f2d3d6b46713f30a9e8b67d54bbf895d0a31fc8f57006cb61855` |

Certificado de assinatura do APK (SHA-256): `4b12d710c0476d0723a2ae4d23d487eff069b98c0be752b5178149a7c29f5e09`
O hash do ZIP do código-fonte e dos PDFs está em `releases/SHA256SUMS.txt` (não podem constar dentro do próprio relatório).
