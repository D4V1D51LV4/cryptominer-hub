# Versão portátil (pendrive)

A versão portátil roda do próprio pendrive, sem instalar, guardando tudo no pendrive.
É feita para o **dono das máquinas** usar nos **seus próprios computadores** — levar o
pendrive de um PC a outro e deixar minerando enquanto usa outra máquina.

## O que ela faz
- Abre com dois cliques em **"CryptoMiner Hub.exe"**, direto do pendrive.
- Já vem configurada (carteira, pool e perfil): não pede nenhuma configuração.
- Com o início automático ligado, **começa a minerar sozinha** assim que abre — sempre
  com a **janela visível** (nada roda escondido).
- Tudo (configuração, histórico, minerador) é salvo **no pendrive**.
- **Para quando** você fecha a janela **ou remove o pendrive**.
- Funciona mesmo num computador sem WebView2, porque ele vai **embutido** no pendrive.

## Estrutura no pendrive
```
CryptoMiner Hub Portatil\
├── CryptoMiner Hub.exe        aplicativo
├── portable.marker            liga o modo portátil
├── integrations\              catálogo (moedas, pools, mineradores)
├── runtime\webview2\          WebView2 embutido (opcional)
├── data\
│   ├── config.json            carteira, pool, perfil, início automático
│   ├── cryptominer-hub.db      histórico (criado no primeiro uso)
│   └── miners\xmrig\...        XMRig já baixado e verificado
└── LEIA-ME.txt
```

## config.json
```json
{
  "auto_start": true,
  "coin_id": "monero",
  "wallet_address": "SEU_ENDERECO_PUBLICO",
  "wallet_name": "Minha carteira principal",
  "pool_id": "supportxmr",
  "server_index": 0,
  "profile": "economico",
  "worker": "pendrive"
}
```
Para desligar o início automático, troque `auto_start` para `false`: aí ele abre
configurado e você inicia com um clique.

## Montar o pendrive
```powershell
npx --prefix apps/desktop tauri build --no-bundle   # gera o executável
./scripts/make-portable.ps1 -Target "E:\CryptoMiner Hub Portatil" `
    -Wallet "SEU_ENDERECO" -Pool supportxmr -Profile economico -AutoStart
```
Opções: `-Profile economico|equilibrado|desempenho`, `-Worker <nome>`, sem `-AutoStart`
para início com um clique, `-NoWebView2` para não embutir o WebView2 (usa o do Windows).

## Limites (iguais aos do app normal)
- **Antivírus:** na primeira vez em cada computador novo, o Windows Defender pode bloquear
  o XMRig. É preciso **liberar manualmente** (Segurança do Windows → Histórico de proteção →
  Permitir no dispositivo). O aplicativo nunca desativa nem contorna o antivírus.
- **Somente máquinas suas.** Minerar em computador de outra pessoa sem autorização é proibido.
- **Temperatura:** se o computador não expõe o sensor, use o LibreHardwareMonitor (veja o
  guia de mineração). Sem leitura, a pausa automática por temperatura não age.
- **Remoção:** remova o pendrive com segurança quando possível; a mineração para ao remover,
  mas retirar no meio de uma gravação pode, raramente, perder parte do histórico local (a
  configuração nunca se perde, pois vem do `config.json`).
