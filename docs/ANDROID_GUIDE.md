# CryptoMiner Hub Mobile (Android)

O aplicativo do celular **monitora e controla** o computador. Ele **não minera** no celular
(regra do Google Play e proteção da bateria do aparelho).

## Requisitos
- Android 10 ou mais novo.
- Celular e computador na **mesma rede Wi-Fi**.
- CryptoMiner Hub Desktop aberto com **Conectar smartphone → acesso ativado**.

## Instalar o APK
1. Copie `CRYPTOMINER-HUB-ANDROID.apk` para o celular (cabo USB, e-mail para si mesmo ou nuvem).
2. Toque no arquivo. O Android pedirá para permitir a instalação pelo app usado (Arquivos, Chrome...). Permita só para esta instalação.
3. Toque em **Instalar**. Em alguns aparelhos (ex.: Xiaomi) o aviso de confirmação some rápido — toque em "Instalar" logo que aparecer.

## Parear
1. No computador: **Conectar smartphone → Gerar QR Code**.
2. No celular: **Parear computador** → permita o uso da câmera → aponte para o QR Code.
3. O celular mostra um código de 6 dígitos. No computador, confira o mesmo código e clique **Autorizar**.

O QR Code vale 5 minutos e só funciona uma vez. A conexão é criptografada e o celular só confia no certificado
daquele computador (impressão digital lida do QR Code).

## Usar
- **Início**: situação, hashrate, temperatura, CPU/GPU, tempo, estimativa (rotulada como projeção) e botões
  Iniciar / Pausar / Retomar / Reiniciar / Encerrar (Encerrar e Reiniciar pedem confirmação) e troca de perfil.
- **Gráficos**: hashrate, temperatura e CPU em tempo real; médias por hora; disponibilidade; recompensas registradas pela pool.
- **Histórico**: sessões e eventos (24 h, 7 ou 30 dias).
- **Ajustes**: escolha quais notificações receber, consulte as configurações do computador, desfaça o pareamento.

"Iniciar" pelo celular usa a última configuração iniciada no computador. Se o computador estiver desligado,
o celular avisa que não consegue iniciar a mineração.

## Notificações
Com o aplicativo aberto, os alertas chegam na hora. Com o app fechado, o Android permite verificar a cada 15 minutos
(WorkManager), então avisos podem atrasar. No Android 13+ é preciso permitir notificações quando o app perguntar.

## Fora de casa
O serviço não é exposto à internet. Para acessar de fora, use uma VPN de sua confiança (ex.: WireGuard, Tailscale)
que coloque o celular na mesma rede do computador. O aplicativo nunca abre portas no roteador.

## Distribuição
- `CRYPTOMINER-HUB-ANDROID.apk`: versão de lançamento assinada com a chave local do publicador.
- `app-debug.apk`: versão de testes (pode ser instalada ao lado da versão de lançamento).
- `CRYPTOMINER-HUB-ANDROID.aab`: pacote para a Google Play (a conta de desenvolvedor e a assinatura da Play são do publicador).
