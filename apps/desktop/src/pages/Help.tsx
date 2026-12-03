import { useState } from "react";
import { Card } from "../components/ui";
import { t } from "../i18n";

const TOPICS: { q: string; a: string }[] = [
  { q: "O que é mineração?", a: "É usar o processador para fazer cálculos que protegem uma rede de criptomoeda. Em troca, a rede paga recompensas, divididas pela pool entre os participantes." },
  { q: "Vou ficar rico minerando no meu computador?", a: "Não. Em computadores comuns o ganho é pequeno e muitas vezes menor que a conta de luz. Use a Calculadora com a sua tarifa para ver o resultado estimado." },
  { q: "O que é uma carteira e qual endereço devo usar?", a: "A carteira é o aplicativo onde suas moedas ficam. Use apenas o ENDEREÇO DE RECEBIMENTO (começa com 4 ou 8 no Monero). Nunca digite sua frase-semente aqui nem em nenhum site." },
  { q: "O que é uma pool?", a: "Um serviço que junta vários mineradores e divide as recompensas conforme o trabalho de cada um. A pool cobra uma taxa e só paga quando seu saldo atinge o pagamento mínimo." },
  { q: "Por que o valor estimado é diferente do que recebi?", a: "Estimativas usam a dificuldade atual da rede e a cotação do momento. O valor real depende da sorte da pool, das taxas, do pagamento mínimo e da variação da cotação. Valores 'REGISTRADO PELA POOL' são os dados oficiais da pool." },
  { q: "Como pauso ou paro?", a: "No Painel use Pausar (mantém o minerador aberto) ou Encerrar (fecha o minerador). Fechar a janela do aplicativo também encerra a mineração." },
  { q: "O antivírus bloqueou o minerador. É vírus?", a: "Antivírus costumam bloquear mineradores porque criminosos os usam escondidos. O XMRig oficial é software livre. O CryptoMiner Hub confere o código SHA-256 do arquivo oficial, mas nunca desativa o antivírus: liberar ou não é decisão sua, em Segurança do Windows > Proteção contra vírus e ameaças > Histórico de proteção." },
  { q: "A temperatura aparece como 'indisponível'.", a: "O Windows nem sempre expõe sensores de temperatura. Sem leitura, a pausa automática por temperatura não pode funcionar. Use o perfil Econômico, mantenha as entradas de ar livres, ou use o LibreHardwareMonitor (versão pronta em github.com/LibreHardwareMonitor/LibreHardwareMonitor/releases → LibreHardwareMonitor.zip): execute como administrador, ative Options → Remote Web Server → Run (porta 8085) e deixe-o aberto. Em processadores Intel o limite do fabricante (TjMax) também é lido, e a pausa automática passa a agir sozinha." },
  { q: "Como configuro o celular?", a: "Em Conectar smartphone, ative o acesso pela rede local, gere o QR Code e escaneie com o CryptoMiner Hub Mobile. Confirme no computador. Você pode revogar o celular a qualquer momento." },
  { q: "O hashrate caiu ou a mineração pausou sozinha.", a: "Pode ser a proteção térmica, o notebook na bateria, outro programa pesado ou a conexão com a pool. Veja o motivo no Painel e os eventos no Histórico." },
  { q: "Como calculo o custo de eletricidade?", a: "Potência (W) ÷ 1000 × horas por dia × tarifa (R$/kWh). Ex.: 65 W por 24 h com tarifa de R$ 0,90 = R$ 1,40 por dia." },
  { q: "Como atualizo o minerador?", a: "Em Mineração > Mineradores instalados, clique em Verificar atualização e depois Atualizar. A versão nova só é usada se o hash conferir; a anterior fica guardada para voltar se algo der errado." },
];

export default function HelpPage() {
  const [q, setQ] = useState("");
  const list = TOPICS.filter((x) => (x.q + x.a).toLowerCase().includes(q.toLowerCase()));
  return (
    <div className="stack" style={{ gap: 14 }}>
      <div className="page-head"><div><h1>{t("help.title")}</h1><p className="subtitle">Respostas simples para as dúvidas mais comuns. O manual completo acompanha o instalador.</p></div></div>
      <input placeholder="Buscar na ajuda…" value={q} onChange={(e) => setQ(e.target.value)} />
      {list.map((x) => (
        <Card key={x.q}><h2 style={{ marginBottom: 6 }}>{x.q}</h2><p style={{ margin: 0 }}>{x.a}</p></Card>
      ))}
    </div>
  );
}
