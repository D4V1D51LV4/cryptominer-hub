# CryptoMiner Hub

Central de mineração de criptomoedas para computadores comuns, com controle pelo celular.

- **Desktop (Windows / Linux)** — Tauri 2 + React + TypeScript + Rust + SQLite. Detecta o hardware,
  mostra moedas compatíveis, instala o minerador **oficial** (XMRig) com verificação SHA-256,
  inicia/pausa/encerra a mineração, protege o computador (bateria, temperatura, limites de CPU),
  calcula rentabilidade com dados reais e guarda o histórico.
- **CryptoMiner Hub Mobile (Android 10+)** — Kotlin + Jetpack Compose + Material 3. Pareamento por
  QR Code, monitoramento em tempo real, controles remotos e notificações. **Não minera no celular.**

> Mineração consome energia e não tem ganho garantido. O aplicativo separa sempre
> **ESTIMATIVAS** (projeções) de valores **REGISTRADOS PELA POOL**.

## Princípios de segurança

- Nunca pede frase-semente nem chave privada; não guarda fundos; não cria carteiras.
- Nunca esconde o minerador, nunca minera sem o usuário mandar, nunca desativa antivírus/firewall.
- Fechar a janela encerra a mineração. Inicialização com o sistema vem desligada.
- Download apenas do repositório oficial, com hash conferido antes de cada execução.
- Acesso pelo celular desligado por padrão, só na rede local, TLS com *pinning*, tokens revogáveis.

## Estrutura

```
apps/desktop/         Aplicativo desktop (React em src/, núcleo Tauri em src-tauri/)
apps/android/         CryptoMiner Hub Mobile (projeto Gradle)
crates/core           Catálogo extensível, validação de carteira/entradas, configurações, perfis
crates/hardware       CPU/GPU/RAM/SO/bateria/temperatura + compatibilidade
crates/storage        SQLite com migrações versionadas (database/migrations)
crates/mining         Instalador verificado, adaptador XMRig, supervisão de processo, APIs de pool, benchmark
crates/profitability  Calculadora e dados de mercado/rede com cache e fontes
crates/security       Tokens, hashes, cofre do SO (Credential Manager/Secret Service), TLS
crates/communication  Serviço REST + WebSocket para o celular (pareamento, sessões, revogação)
crates/telemetry      Histórico consolidado e exportação CSV/XLSX
integrations/         Catálogo JSON: moedas, pools, mineradores (adicionável sem recompilar)
packages/api-contracts OpenAPI da API local
docs/                 Manuais e documentação técnica
scripts/              Compilação, testes e empacotamento
```

## Compilar

Veja [docs/INSTALLATION.md](docs/INSTALLATION.md) (seção "Compilação") e os scripts em `scripts/`.

```powershell
./scripts/test.ps1          # todos os testes automatizados
./scripts/build-windows.ps1 # instaladores .exe e .msi
./scripts/build-android.ps1 # APKs debug e release + AAB
./scripts/package.ps1       # monta releases/ com hashes SHA-256
```

## Documentação

- [Manual do usuário](docs/USER_GUIDE.md) · [Instalação](docs/INSTALLATION.md) · [Guia de mineração](docs/MINING_GUIDE.md)
- [Celular](docs/ANDROID_GUIDE.md) · [Segurança](docs/SECURITY_GUIDE.md) · [API](docs/API.md)
- [Versão portátil (pendrive)](docs/PORTABLE_GUIDE.md) · [Problemas comuns](docs/TROUBLESHOOTING.md) · [Perguntas frequentes](docs/FAQ.md) · [Dependências](docs/DEPENDENCIES.md)
- [Relatório técnico](docs/TECHNICAL_REPORT.md)

Licença: MIT (veja [LICENSE](LICENSE)). O XMRig é GPL-3.0 e é baixado separadamente, sob demanda.
