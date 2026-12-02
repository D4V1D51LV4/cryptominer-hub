# Manual do usuário — CryptoMiner Hub

Este manual explica, passo a passo e sem termos técnicos, como usar o CryptoMiner Hub no computador e no celular.

## 1. O que é mineração
Algumas criptomoedas, como o **Monero (XMR)**, são mantidas por computadores do mundo todo que fazem cálculos
para confirmar transações. Quem ajuda nesse trabalho recebe uma pequena recompensa na própria moeda.
Como um computador sozinho raramente "ganha" um bloco, as pessoas se juntam em **pools**, que dividem as
recompensas conforme o trabalho de cada um.

**Importante:** em computadores comuns o ganho é pequeno e pode ser **menor que a conta de luz**. Nenhum ganho é garantido.

## 2. Como o aplicativo funciona
1. Analisa o seu computador e diz quais moedas ele consegue minerar.
2. Instala o minerador oficial **XMRig**, conferindo que o arquivo é o original (código SHA-256).
3. Você informa o endereço da **sua** carteira e escolhe uma pool.
4. Ao clicar em **INICIAR MINERAÇÃO**, o XMRig trabalha e as recompensas vão da pool direto para a sua carteira.
5. O painel mostra tudo em tempo real; o celular pareado também.

O aplicativo **não** guarda dinheiro, **não** cria carteira e **nunca** pede frase-semente ou senha da carteira.

![Painel](images/dashboard.png)

## 3. Instalar no Windows
1. Dê dois cliques em `CRYPTOMINER-HUB-WINDOWS-x64-SETUP.exe`.
2. Se o Windows mostrar "O Windows protegeu o computador" (SmartScreen), clique em **Mais informações → Executar assim mesmo**. Isso acontece porque o instalador ainda não tem assinatura digital comercial.
3. Clique em **Avançar** até **Concluir**. Um atalho é criado no menu Iniciar.
4. Para desinstalar: **Configurações → Aplicativos → CryptoMiner Hub → Desinstalar**.

Também existe a versão `.msi` (útil para empresas).

## 4. Instalar no Linux
- **AppImage:** dê permissão de execução (`chmod +x CryptoMiner*.AppImage`) e abra com dois cliques.
- **DEB (Ubuntu/Debian):** abra o arquivo `.deb` na Central de Programas, ou `sudo apt install ./cryptominer-hub_1.0.0_amd64.deb`.

## 5. Instalar no Android
Veja o [guia do celular](ANDROID_GUIDE.md). Resumo: copie o arquivo `CRYPTOMINER-HUB-ANDROID.apk` para o celular,
toque nele e permita "instalar de fontes desconhecidas" para o gerenciador de arquivos quando o Android pedir.

## 6. Identificar o hardware
Abra **Meu computador**. Você verá processador, memória, placa de vídeo, sistema e se o notebook está na bateria.
A lista "Moedas e algoritmos" mostra o que é **compatível**, **compatível com limitações** ou **incompatível**, com o motivo.
Nenhuma mineração acontece nessa tela.

![Meu computador](images/hardware.png)

## 7. Criar ou obter uma carteira
1. Baixe uma carteira Monero confiável: a oficial em <https://www.getmonero.org/downloads/> ou Cake Wallet / Feather Wallet.
2. Crie a carteira e **anote a frase-semente (25 palavras) em papel**. Guarde longe do computador. Quem tiver essas palavras tem o seu dinheiro.
3. Na carteira, copie o **endereço de recebimento** (começa com **4** ou **8**, tem 95 caracteres).
4. No CryptoMiner Hub, vá em **Carteiras → Adicionar carteira**, dê um nome e cole o endereço.
   O aplicativo confere o formato e o código de verificação do endereço. Se aparecer erro, copie de novo.

Riscos: um endereço digitado errado, de outra moeda ou de rede de teste faz as recompensas serem **perdidas para sempre**.

## 8. Configurar uma pool
Em **Pools** compare taxa, pagamento mínimo e forma de pagamento. Para começar, uma pool com taxa baixa e
pagamento mínimo baixo é a opção mais simples. Clique na pool, escolha o servidor e use **Testar conexão**.
Pools são serviços de terceiros: as regras e taxas podem mudar — confira no site delas.
Você também pode **cadastrar uma pool manualmente** (servidor, porta, TLS, servidor alternativo).

## 9. Iniciar a mineração
- Na primeira vez, o **assistente** conduz tudo e termina no botão **INICIAR MINERAÇÃO**.

![Assistente — escolha da moeda](images/wizard-3-moeda.png)

![Assistente — validação da carteira](images/wizard-4-carteira-validacao.png)

- Depois, use o botão grande no **Painel**.
O minerador aparece com nome, versão e número do processo (PID). Ele também aparece no Gerenciador de Tarefas como `xmrig.exe`.

## 10. Pausar e encerrar
- **Pausar**: o minerador continua aberto, mas para de calcular. **Retomar** volta.
- **Encerrar**: fecha o minerador. Ele **não** reinicia sozinho.
- **Fechar a janela** do CryptoMiner Hub também encerra a mineração.

## 11. Configurar o desempenho
Perfis:
- **Econômico** — cerca de 1/4 das threads, prioridade baixa (recomendado para notebooks).
- **Equilibrado** — cerca de metade das threads.
- **Desempenho** — cerca de 3/4 das threads, sempre deixando folga ao sistema.
- **Personalizado** (modo avançado) — você define threads e prioridade.

Proteções em **Configurações**: pausar na bateria (ligado por padrão) e pausa por temperatura.
Se a temperatura aparecer como **indisponível**, a pausa por temperatura não pode agir — o aplicativo avisa isso.

## 12. Verificar os ganhos
O Painel separa:
- **ESTIMATIVA** (borda tracejada, etiqueta amarela): projeção calculada pelo aplicativo com a dificuldade da rede e a cotação do momento.
- **REGISTRADO PELA POOL** (etiqueta verde): saldo pendente, total pago e pagamentos, lidos da própria pool.

Só os valores "registrados pela pool" correspondem ao que a pool reconhece. Pagamentos só ocorrem ao atingir o pagamento mínimo.

## 13. Calcular o custo de eletricidade
Fórmula: **potência (W) ÷ 1000 × horas por dia × tarifa (R$/kWh)**.
Exemplo: 65 W por 24 h a R$ 0,90/kWh = 65 ÷ 1000 × 24 × 0,90 = **R$ 1,40 por dia** (≈ R$ 42 por mês).
Na **Calculadora**, informe a tarifa da sua conta de luz e o consumo do computador (um medidor de tomada dá o valor real).
A calculadora mostra receita, taxas, custos, resultado diário, 30 e 90 dias e o ponto de equilíbrio, com fonte e horário dos dados.

![Calculadora](images/calculator.png)

## 14. Configurar o celular
1. No computador: **Conectar smartphone → Ativar acesso pelo celular**. (O Windows pode perguntar sobre o firewall: permita só em **rede privada**.)
2. Clique em **Gerar QR Code**.
3. No celular: abra o CryptoMiner Hub Mobile → **Parear computador** → aponte para o QR Code.
4. Confira o código de 6 dígitos e clique em **Autorizar** no computador.
Para remover um celular: **Conectar smartphone → Revogar**.

![Conectar smartphone](images/pairing.png)

<img src="images/android-pair.png" width="240" alt="Tela de pareamento do CryptoMiner Hub Mobile"> <img src="images/android-mining.png" width="240" alt="Celular acompanhando a mineração do computador">


## 15. Solucionar erros
Veja [TROUBLESHOOTING.md](TROUBLESHOOTING.md). Os casos mais comuns: antivírus bloqueou o minerador, carteira inválida,
pool inacessível, temperatura indisponível, celular não conecta.

## 16. Atualizar o aplicativo
- **Minerador:** Mineração → Mineradores instalados → **Verificar atualização** → **Atualizar**. A versão anterior fica guardada (**Voltar versão anterior**).
- **Aplicativo:** instale a versão nova por cima (as configurações e o histórico são mantidos na pasta de dados).
- **Catálogo de moedas/pools:** novos arquivos podem ser colocados na pasta `catalog` dos dados do aplicativo (modo avançado → Moedas → Recarregar catálogo).
