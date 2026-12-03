# Guia técnico de mineração

## Perfil validado: Monero (XMR) · RandomX (`rx/0`) · CPU · XMRig 6.27.0
- **Requisitos:** x86_64 ou ARM64; ≈2,4 GB de RAM livre para o modo rápido (dataset 2080 MB + cache 256 MB), ≈512 MB no modo leve; AES recomendado.
- **Execução:** `xmrig --config <dados>/work/xmrig-config.json`. O arquivo é gerado pelo aplicativo (JSON serializado) com:
  `background=false`, API HTTP em `127.0.0.1:<porta aleatória>` com token aleatório, `cpu.max-threads-hint` conforme o perfil, `priority`, `yield`,
  `randomx.rdmsr/wrmsr=false` (sem driver MSR), OpenCL/CUDA desligados, `donate-level=1` (mínimo dos binários oficiais), pools com o servidor escolhido primeiro e os demais como reserva (failover), `rig-id` = nome do equipamento.
- **Estatísticas:** `GET /2/summary` (hashrate 10 s/60 s/15 min, shares, conexão, ping, huge pages). Pausa/retomada: JSON-RPC `pause`/`resume`.
- **Benchmark:** `--bench=1M` sem pool; o aplicativo lê o hashrate pela API e encerra após estabilizar (até 180 s).

## Perfis
| Perfil | max-threads-hint | Prioridade | yield |
|---|---|---|---|
| Econômico | 25% | 0 (ociosa) | sim |
| Equilibrado | 50% | 1 | sim |
| Desempenho | 75% | 2 | sim |
| Personalizado | 5–100% | 0–5 | configurável |

## Proteções
- **Bateria:** pausa quando o notebook está só na bateria (padrão), retoma na tomada.
- **Temperatura:** pausa no limite do usuário ou na temperatura crítica informada pelo sensor − margem (15 °C); retoma 10 °C abaixo.
  Não há limite universal inventado. Sem sensor legível, a interface informa que a proteção não pode agir.
  Fontes: Linux `hwmon` (via sysinfo); Windows: servidor web local do LibreHardwareMonitor (`127.0.0.1:8085/data.json`, versões 0.9.x — temperatura "CPU Package" e TjMax = temperatura do núcleo + "Distance to TjMax"), WMI de versões antigas do LibreHardwareMonitor/OpenHardwareMonitor, ou zona térmica ACPI (aproximação, exige admin).
  Validado neste notebook: 82–83 °C minerando, TjMax 100 °C → pausa automática em 85 °C, retomada em 75 °C.
- **Falhas:** reinício automático com espera crescente, no máximo N vezes; nunca após parada pelo usuário.
- **Integridade:** SHA-256 do executável conferido a cada início.
- **Suspensão:** retomada do sistema é detectada e registrada; o XMRig reconecta à pool sozinho.

## Pools (dados conferidos em 2026-12-01)
| Pool | Servidores | Taxa | Pagamento mínimo | Ganhos via API |
|---|---|---|---|---|
| SupportXMR | pool.supportxmr.com 3333, 5555, 7777, 443 (TLS) | 0,6% PPLNS (`/api/config`) | 0,3 XMR (padrão) | sim (`/api/miner/<end>/stats`, `/payments`) |
| MoneroOcean | gulf.moneroocean.stream 10001, 443 (TLS) | 0% (taxa de saque < 4 XMR) | 0,003 XMR (mín.), 0,3 padrão | sim |
| HashVault | pool.hashvault.pro 443 (TLS) | não confirmada por API | consulte | não |
| P2Pool | 127.0.0.1:3333 (nó próprio) | 0% | — | não |
| Solo | 127.0.0.1:18081 (monerod) | — | — | não |

## Fórmulas de rentabilidade
- moedas/dia = hashrate × horas × 3600 ÷ dificuldade × recompensa do bloco
- receita bruta = moedas/dia × cotação; taxas = receita × (pool% + minerador%)
- energia = W ÷ 1000 × horas × tarifa; receita líquida = bruta − taxas − custos; resultado = líquida − energia
- ponto de equilíbrio: tarifa máx. = receita líquida ÷ kWh/dia; cotação mín. = (energia + custos) ÷ moedas líquidas/dia

Fontes: dificuldade/recompensa — SupportXMR `network/stats` (alternativa MoneroOcean); cotação — CoinGecko (alternativa Kraken + câmbio BCE/Frankfurter). Cache em SQLite; quando a atualização falha, o último valor é exibido marcado como desatualizado.

## Extensão
- **Nova moeda/pool/minerador:** arquivos JSON no catálogo (veja CONTRIBUTING.md).
- **GPU:** a detecção (NVIDIA via nvidia-smi, AMD/Intel via WMI/DRM, CUDA/OpenCL) já existe; falta um adaptador de minerador GPU validado e perfis no catálogo.
- **ASIC (Bitcoin):** previsto como monitoramento; nenhum adaptador implementado nesta versão.
