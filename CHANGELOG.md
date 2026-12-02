# Changelog

## 1.0.0 — 2026-12-02
### Desktop
- Assistente de 9 etapas, modos Simples/Avançado, 12 telas (Painel, Mineração, Meu computador, Moedas, Pools, Carteiras, Calculadora, Histórico, Conectar smartphone, Configurações, Ajuda).
- Detecção de CPU (instruções, AES, caches), GPU (WMI/registro/nvidia-smi/DRM), RAM, SO, bateria e temperatura (quando exposta).
- Perfil validado: Monero (RandomX) em CPU com XMRig 6.27.0 oficial; Bitcoin listado só como monitoramento ASIC futuro.
- Instalação/atualização/reversão/remoção do minerador com verificação SHA-256.
- Supervisão: estados, pausa/retomada, reinício automático limitado após falha, proteção por bateria e temperatura, alerta de queda de hashrate.
- Calculadora com fontes reais (CoinGecko/Kraken/Frankfurter, SupportXMR/MoneroOcean) e cache.
- Histórico SQLite, gráficos e exportação CSV/XLSX/PDF.
- Serviço local HTTPS/WSS para o celular com pareamento por QR Code.
### Android
- CryptoMiner Hub Mobile: pareamento, painel em tempo real, controles com confirmação, perfis, gráficos, histórico, notificações configuráveis, verificação em segundo plano.
