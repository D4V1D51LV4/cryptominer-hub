# Solução de problemas

| Sintoma | Causa provável | O que fazer |
|---|---|---|
| "O antivírus do sistema bloqueou o minerador" | Windows Defender e outros classificam mineradores como "aplicativo potencialmente indesejado" (às vezes como `Trojan:Win64/...Miner`) porque criminosos os usam escondidos. | O CryptoMiner Hub **não** desativa nem contorna o antivírus. Se você confia no XMRig oficial (o app confere o SHA-256), libere você mesmo: Segurança do Windows → Proteção contra vírus e ameaças → Histórico de proteção → item → Ações → Permitir no dispositivo. Depois clique em Instalar novamente. |
| Mineração parou sozinha e "o arquivo xmrig.exe foi apagado" | O Defender pode detectar o XMRig **em execução** com outra assinatura (ex.: `Trojan:Win64/HashvaultMiner.A`), mesmo após você ter liberado a primeira detecção (`...HashvaultMiner!rfn`). Ele encerra o processo e apaga o arquivo. | Libere também essa detecção no Histórico de proteção (Permitir no dispositivo) e reinstale o minerador em Mineração → Mineradores instalados. O app não reinicia sozinho nesse caso e não mostra números antigos. |
| "Falha na verificação de integridade" | Download corrompido ou alterado. | O arquivo foi descartado. Tente novamente; se persistir, não use a rede atual (pode haver interceptação). |
| "O executável do minerador foi alterado" | Arquivo modificado depois da instalação. | Remova e reinstale em Mineração → Mineradores instalados. |
| Endereço da carteira inválido | Erro de cópia, espaço, endereço de outra moeda ou de rede de teste. | Copie de novo da carteira, pelo botão "copiar". Endereços Monero têm 95 caracteres e começam com 4 ou 8. |
| Fica em "Conectando" | Pool fora do ar ou porta bloqueada pela rede. | Pools → Testar conexão; escolha outro servidor (ex.: porta 443 com TLS). |
| "Desconectada" | Internet caiu ou pool instável. | O XMRig tenta reconectar sozinho e usa servidores reservas da mesma pool. |
| "Não inicia: notebook na bateria" | Proteção ligada por padrão. | Conecte à tomada ou desligue "Pausar na bateria" em Configurações. |
| Temperatura "indisponível" | Windows não expõe o sensor. | Sem leitura, a pausa por temperatura não age. Use perfil Econômico, ou o LibreHardwareMonitor: baixe a versão pronta (`LibreHardwareMonitor.zip` em Releases — não o "Download ZIP" do código), execute como administrador e ative **Options → Remote Web Server → Run** (porta 8085). Em CPUs Intel o TjMax também é lido e a pausa automática fica em TjMax − 15 °C. |
| Hashrate baixo | Poucos recursos livres, modo leve por pouca RAM, sem huge pages. | Feche programas pesados; com ≥2,4 GB livres o RandomX usa o modo rápido. Executar como administrador uma vez habilita huge pages (opcional). |
| Celular "computador inacessível" | Redes diferentes, acesso desativado, firewall bloqueando. | Mesmo Wi-Fi; ative o acesso em Conectar smartphone; permita o app no firewall para rede **privada**. |
| Celular "acesso revogado" | O aparelho foi revogado no computador. | Ajustes → Desfazer pareamento e pareie de novo. |
| "Dados de mercado desatualizados" | APIs de cotação/rede indisponíveis. | O app mostra o último valor guardado e avisa; tente "Atualizar dados" mais tarde. |
| SmartScreen ao instalar | Instalador sem assinatura comercial. | "Mais informações → Executar assim mesmo" se baixou de fonte confiável. |

Registros: Histórico → Eventos; no modo avançado, Mineração → Saída do minerador. Dados ficam em `%APPDATA%\com.cryptominerhub.desktop` (Windows) ou `~/.local/share/com.cryptominerhub.desktop` (Linux).
