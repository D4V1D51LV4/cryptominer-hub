# Componentes de terceiros

O código deste projeto usa a [licença MIT](LICENSE). Os componentes abaixo, inclusive o XMRig
(GPL-3.0, baixado sob demanda), mantêm as próprias licenças.

## Minerador (baixado sob demanda, NÃO embutido no instalador)

| Componente | Licença | Origem oficial | Verificação |
|---|---|---|---|
| XMRig 6.27.0 | GPL-3.0 | https://github.com/xmrig/xmrig/releases | SHA-256 fixado no catálogo (`integrations/miners/xmrig.json`) + SHA256SUMS interno do pacote |

O XMRig é baixado somente quando o usuário clica em **Instalar** na tela *Mineradores*.
Os binários oficiais doam 1% do tempo de mineração aos desenvolvedores do XMRig.

## Serviços de dados externos (consultados em tempo de execução)

| Serviço | Uso | URL |
|---|---|---|
| CoinGecko | Cotação XMR (BRL/USD/EUR) | https://api.coingecko.com |
| Kraken | Cotação alternativa (USD/EUR) | https://api.kraken.com |
| Frankfurter (BCE) | Câmbio USD→BRL na alternativa | https://api.frankfurter.dev |
| SupportXMR | Dados da rede, estatísticas e pagamentos da pool | https://supportxmr.com/api |
| MoneroOcean | Dados da rede (alternativa), estatísticas da pool | https://api.moneroocean.stream |
| GitHub API | Verificação de novas versões do XMRig | https://api.github.com |

## Bibliotecas

As bibliotecas Rust, npm e Android (Gradle) e suas licenças estão declaradas em
`Cargo.lock`, `apps/desktop/package-lock.json` e `apps/android/gradle/libs.versions.toml`.
Um inventário gerado está em `docs/DEPENDENCIES.md`.
