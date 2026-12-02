import { useState } from "react";
import { useApp } from "../context";
import { api } from "../services/api";
import type { AppSettings } from "../services/types";
import { Alert, Card, Tip, useAction, useLoad } from "../components/ui";
import { t, setLang } from "../i18n";

export default function SettingsPage() {
  const { settings, saveSettings, advanced, snapshot } = useApp();
  const [s, setS] = useState<AppSettings>(settings);
  const { busy, error, run } = useAction();
  const [ok, setOk] = useState(false);
  const info = useLoad(() => api.appInfo(), []);
  const up = (patch: Partial<AppSettings>) => { setOk(false); setS({ ...s, ...patch }); };
  const num = (v: string) => (v.trim() === "" ? null : Number(v));
  const th = snapshot?.thermal;

  return (
    <div className="stack" style={{ gap: 14 }}>
      <div className="page-head">
        <div><h1>{t("nav.settings")}</h1><p className="subtitle">Valores padrão são conservadores.</p></div>
        <button className="btn primary" disabled={busy} onClick={() => run(async () => { const r = await saveSettings(s); setS(r); setLang(r.language); setOk(true); })}>{t("btn.save")}</button>
      </div>
      {error && <Alert kind="err">{error}</Alert>}
      {ok && <Alert kind="ok">Configurações salvas.</Alert>}
      <div className="grid g2">
        <Card title="Geral">
          <div className="stack">
            <label className="field">Idioma<select value={s.language} onChange={(e) => up({ language: e.target.value })}><option value="pt-BR">Português (Brasil)</option><option value="en">English (parcial)</option><option value="es">Español (parcial)</option></select></label>
            <label className="field">Modo da interface<select value={s.ui_mode} onChange={(e) => up({ ui_mode: e.target.value as any })}><option value="simples">Simples (iniciantes)</option><option value="avancado">Avançado</option></select></label>
            <label className="field">Nome deste equipamento na pool<input value={s.worker_name} onChange={(e) => up({ worker_name: e.target.value })} maxLength={32} /></label>
            <label className="field">Intervalo de atualização (segundos)<input type="number" min={1} max={60} value={s.refresh_interval_ms / 1000} onChange={(e) => up({ refresh_interval_ms: Number(e.target.value) * 1000 })} /></label>
            <label className="row"><input type="checkbox" checked={s.notify_desktop} onChange={(e) => up({ notify_desktop: e.target.checked })} /> Notificações do sistema para alertas e erros</label>
            <label className="row"><input type="checkbox" checked={s.autostart} onChange={(e) => up({ autostart: e.target.checked })} /> Abrir o CryptoMiner Hub ao ligar o computador <Tip text="Desativado por padrão. Abre apenas o aplicativo; a mineração NÃO começa sozinha." /></label>
          </div>
        </Card>
        <Card title="Proteção do computador">
          <div className="stack">
            <label className="row"><input type="checkbox" checked={s.stop_on_battery} onChange={(e) => up({ stop_on_battery: e.target.checked })} /> Pausar a mineração quando o notebook estiver só na bateria</label>
            <label className="row"><input type="checkbox" checked={s.thermal.enabled} onChange={(e) => up({ thermal: { ...s.thermal, enabled: e.target.checked } })} /> Pausa automática por temperatura</label>
            {th && <Alert kind={th.sensor_available ? "info" : "warn"}>{th.message}</Alert>}
            <div className="grid g2">
              <label className="field">Pausar em (°C)<input type="number" value={s.thermal.cpu_pause_c ?? ""} placeholder="limite do sensor − margem" onChange={(e) => up({ thermal: { ...s.thermal, cpu_pause_c: num(e.target.value) } })} /></label>
              <label className="field">Retomar abaixo de (°C)<input type="number" value={s.thermal.cpu_resume_c ?? ""} placeholder="pausa − 10" onChange={(e) => up({ thermal: { ...s.thermal, cpu_resume_c: num(e.target.value) } })} /></label>
            </div>
            <p className="small muted">Não existe um limite universal: consulte a temperatura máxima indicada pelo fabricante do seu processador. Se o campo ficar vazio, usamos a temperatura crítica informada pelo próprio sensor menos {s.thermal.margin_below_critical_c} °C (quando o sensor informa).</p>
            <label className="row"><input type="checkbox" checked={s.auto_restart_on_crash} onChange={(e) => up({ auto_restart_on_crash: e.target.checked })} /> Reiniciar o minerador se ele fechar sozinho (máx. {s.max_auto_restarts} vezes) <Tip text="Nunca reinicia se você encerrou a mineração." /></label>
            <label className="field">Alertar queda de desempenho acima de (%)<input type="number" value={s.hashrate_drop_alert_percent} onChange={(e) => up({ hashrate_drop_alert_percent: Number(e.target.value) })} /></label>
          </div>
        </Card>
        {advanced && (
          <Card title="Perfil personalizado (avançado)">
            <div className="stack">
              <label className="field">Threads usadas: {s.custom.threads_percent}%<input type="range" min={5} max={100} step={5} value={s.custom.threads_percent} onChange={(e) => up({ custom: { ...s.custom, threads_percent: Number(e.target.value) } })} /></label>
              <label className="field">Prioridade do processo (0 = ociosa … 5 = máxima)<input type="number" min={0} max={5} value={s.custom.priority} onChange={(e) => up({ custom: { ...s.custom, priority: Number(e.target.value) } })} /></label>
              <label className="row"><input type="checkbox" checked={s.custom.yield_cpu} onChange={(e) => up({ custom: { ...s.custom, yield_cpu: e.target.checked } })} /> Ceder CPU para outros programas</label>
              {s.custom.threads_percent > 90 && <Alert kind="warn">Usar quase todas as threads deixa o computador lento e mais quente.</Alert>}
              <p className="small muted">Intensidade e limite de GPU ficam disponíveis quando houver um perfil de GPU validado.</p>
            </div>
          </Card>
        )}
        <Card title="Sobre">
          {info.data && (
            <table><tbody>
              <tr><th>Versão</th><td>{info.data.version}</td></tr>
              <tr><th>Sistema</th><td>{info.data.os} {info.data.arch}</td></tr>
              <tr><th>Pasta de dados</th><td className="small mono">{info.data.data_dir}</td></tr>
              <tr><th>Banco de dados</th><td>esquema v{info.data.db_schema}</td></tr>
            </tbody></table>
          )}
          <p className="small muted">Atualizações do aplicativo: verifique a página de lançamentos do projeto. A atualização automática assinada exige um servidor de distribuição configurado pelo publicador (veja docs/INSTALLATION.md).</p>
        </Card>
      </div>
    </div>
  );
}
