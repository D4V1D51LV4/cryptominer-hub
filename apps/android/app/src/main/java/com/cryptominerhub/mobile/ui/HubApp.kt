package com.cryptominerhub.mobile.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.cryptominerhub.mobile.data.Conn
import com.cryptominerhub.mobile.data.HubRepository
import com.cryptominerhub.mobile.data.Point
import com.cryptominerhub.mobile.domain.Snapshot
import com.cryptominerhub.mobile.domain.parseQr
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import kotlinx.coroutines.launch
import androidx.activity.compose.rememberLauncherForActivityResult

@Composable
fun HubApp() {
    val ctx = LocalContext.current
    val repo = remember { HubRepository.get(ctx) }
    val paired by repo.paired.collectAsState()
    Surface(Modifier.fillMaxSize(), color = HubColors.Bg) {
        if (paired == null) PairScreen(repo) else MainScreen(repo)
    }
}

// ------------------------------------------------------------------ pareamento

@Composable
fun PairScreen(repo: HubRepository) {
    val scope = rememberCoroutineScope()
    var status by remember { mutableStateOf<String?>(null) }
    var short by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    val launcher = rememberLauncherForActivityResult(ScanContract()) { res ->
        val text = res.contents ?: return@rememberLauncherForActivityResult
        val qr = parseQr(text)
        if (qr == null) { status = "Este QR Code não é de um CryptoMiner Hub."; return@rememberLauncherForActivityResult }
        short = qr.short
        busy = true
        status = "Confirme no computador \"${qr.name}\" que o código exibido é ${qr.short}."
        scope.launch {
            repo.pair(qr).onSuccess { status = null }.onFailure { status = it.message ?: "Falha no pareamento." }
            busy = false
        }
    }
    Column(Modifier.fillMaxSize().systemBarsPadding().padding(24.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Text("CryptoMiner Hub Mobile", fontSize = 24.sp, fontWeight = FontWeight.Bold)
        Text("Acompanhe e controle a mineração do seu computador. Este aplicativo NÃO minera no celular.", color = HubColors.Muted)
        HubCard {
            Text("Como conectar", fontWeight = FontWeight.SemiBold)
            Spacer(Modifier.height(8.dp))
            listOf(
                "1. No computador, abra o CryptoMiner Hub.",
                "2. Entre em \"Conectar smartphone\" e ative o acesso pela rede local.",
                "3. Clique em \"Gerar QR Code\".",
                "4. Toque no botão abaixo e aponte a câmera para o QR Code.",
                "5. Confirme a conexão no computador.",
            ).forEach { Text(it, modifier = Modifier.padding(vertical = 2.dp)) }
            Spacer(Modifier.height(6.dp))
            Text("O celular e o computador precisam estar na mesma rede Wi-Fi.", color = HubColors.Muted, fontSize = 13.sp)
        }
        Button(
            onClick = {
                launcher.launch(ScanOptions().setDesiredBarcodeFormats(ScanOptions.QR_CODE).setPrompt("Aponte para o QR Code do CryptoMiner Hub").setBeepEnabled(false).setOrientationLocked(false))
            },
            enabled = !busy,
            modifier = Modifier.fillMaxWidth().height(56.dp),
        ) { Icon(Icons.Default.QrCodeScanner, null); Spacer(Modifier.width(8.dp)); Text("Parear computador") }
        if (busy) LinearProgressIndicator(Modifier.fillMaxWidth())
        short?.takeIf { busy }?.let { Text("Código: $it", fontSize = 28.sp, fontWeight = FontWeight.Bold, letterSpacing = 4.sp) }
        status?.let { Text(it, color = if (busy) HubColors.Text else HubColors.Yellow) }
    }
}

// ------------------------------------------------------------------ principal

@Composable
fun MainScreen(repo: HubRepository) {
    var tab by remember { mutableIntStateOf(0) }
    Scaffold(
        containerColor = HubColors.Bg,
        bottomBar = {
            NavigationBar(containerColor = HubColors.Surface) {
                listOf(Icons.Default.Dashboard to "Início", Icons.Default.ShowChart to "Gráficos", Icons.Default.History to "Histórico", Icons.Default.Settings to "Ajustes")
                    .forEachIndexed { i, (icon, label) ->
                        NavigationBarItem(selected = tab == i, onClick = { tab = i }, icon = { Icon(icon, null) }, label = { Text(label) })
                    }
            }
        },
    ) { pad ->
        Box(Modifier.padding(pad).fillMaxSize()) {
            when (tab) {
                0 -> HomeScreen(repo)
                1 -> ChartsScreen(repo)
                2 -> HistoryScreen(repo)
                else -> SettingsScreen(repo)
            }
        }
    }
}

@Composable
fun HubCard(modifier: Modifier = Modifier, border: Color = HubColors.Border, content: @Composable ColumnScope.() -> Unit) {
    Card(
        modifier = modifier.fillMaxWidth(),
        colors = CardDefaults.cardColors(containerColor = HubColors.Surface),
        border = androidx.compose.foundation.BorderStroke(1.dp, border),
        shape = RoundedCornerShape(14.dp),
    ) { Column(Modifier.padding(16.dp), content = content) }
}

@Composable
fun StatBox(label: String, value: String, modifier: Modifier = Modifier, hint: String? = null) {
    Column(modifier.clip(RoundedCornerShape(12.dp)).background(HubColors.Surface).padding(12.dp)) {
        Text(label, color = HubColors.Muted, fontSize = 12.sp)
        Text(value, fontSize = 19.sp, fontWeight = FontWeight.SemiBold)
        hint?.let { Text(it, color = HubColors.Muted, fontSize = 11.sp) }
    }
}

fun stateColor(s: String) = when (s) {
    "mining" -> HubColors.Green
    "paused", "connecting", "starting" -> HubColors.Yellow
    "error", "disconnected" -> HubColors.Red
    else -> HubColors.Muted
}

@Composable
fun ConnBanner(conn: Conn, error: String?) {
    val (txt, col) = when (conn) {
        Conn.Online -> "Conectado" to HubColors.Green
        Conn.Connecting -> "Conectando ao computador…" to HubColors.Yellow
        Conn.Offline -> "Computador inacessível: ligado, com o app aberto e na mesma rede?" to HubColors.Red
        Conn.Revoked -> "Acesso revogado no computador. Desfaça o pareamento em Ajustes e pareie de novo." to HubColors.Red
        Conn.NotPaired -> "Não pareado" to HubColors.Muted
    }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.size(9.dp).clip(CircleShape).background(col))
        Spacer(Modifier.width(8.dp))
        Text(txt, color = col, fontSize = 13.sp)
    }
    if (conn != Conn.Online && error != null && conn != Conn.Revoked) Text(error, color = HubColors.Muted, fontSize = 11.sp)
}

@Composable
fun HomeScreen(repo: HubRepository) {
    val snap by repo.snapshot.collectAsState()
    val conn by repo.conn.collectAsState()
    val err by repo.error.collectAsState()
    val paired by repo.paired.collectAsState()
    val scope = rememberCoroutineScope()
    var confirm by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    val s = snap ?: Snapshot()
    val online = conn == Conn.Online

    fun act(a: String) {
        busy = true
        scope.launch { repo.command(a); busy = false }
    }

    Column(Modifier.fillMaxSize().systemBarsPadding().padding(16.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text(s.computerName.ifBlank { paired?.name ?: "Computador" }, fontSize = 22.sp, fontWeight = FontWeight.Bold)
        ConnBanner(conn, err)
        HubCard(border = stateColor(s.state).copy(alpha = 0.5f)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.size(12.dp).clip(CircleShape).background(stateColor(s.state)))
                Spacer(Modifier.width(10.dp))
                Text(s.stateLabel, fontSize = 20.sp, fontWeight = FontWeight.SemiBold, color = stateColor(s.state))
            }
            s.run?.let { r ->
                Spacer(Modifier.height(6.dp))
                Text("${r.symbol} · ${r.algorithm} · ${r.minerName} ${r.version}", color = HubColors.Muted, fontSize = 13.sp)
                Text("Pool ${r.poolName} · equipamento ${r.worker} · perfil ${profileLabel(r.profile)}", color = HubColors.Muted, fontSize = 13.sp)
            }
            if (s.pauseReasons.isNotEmpty()) Text("Pausada: ${s.pauseReasons.joinToString { reasonPt(it) }}", color = HubColors.Yellow, fontSize = 13.sp)
            s.lastError?.let { Text(it.lineSequence().first(), color = HubColors.Red, fontSize = 13.sp) }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            StatBox("Hashrate", fmtHashrate(s.stats?.hashrate10s), Modifier.weight(1f), "média ${fmtHashrate(s.stats?.hashrateAvg)}")
            StatBox("Tempo minerando", fmtDuration(s.stats?.uptime ?: 0), Modifier.weight(1f), "shares ${s.stats?.sharesAccepted ?: 0}/${s.stats?.sharesRejected ?: 0}")
        }
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            StatBox("CPU", "${(s.system?.cpu ?: 0.0).toInt()}%", Modifier.weight(1f), "temp. ${fmtTemp(s.system?.cpuTemp?.celsius)}")
            val g = s.system?.gpus?.firstOrNull()
            StatBox("GPU", g?.usage?.let { "${it.toInt()}%" } ?: "—", Modifier.weight(1f), g?.temp?.let { "temp. ${fmtTemp(it)}" } ?: "não monitorada")
        }
        s.estimate?.let { e ->
            HubCard(border = HubColors.Yellow.copy(alpha = 0.4f)) {
                Text("ESTIMATIVA (projeção, não é pagamento)", color = HubColors.Yellow, fontSize = 12.sp, fontWeight = FontWeight.Bold)
                Text("${fmtCoin(e.coinPerDay, e.symbol)} / dia ≈ ${fmtMoney(e.fiatPerDay, e.currency)}", fontSize = 17.sp)
                e.energyCostDay?.let { Text("Energia: ${fmtMoney(it, e.currency)} / dia · resultado ${fmtMoney(e.resultDay, e.currency)}", color = HubColors.Muted, fontSize = 13.sp) }
                if (e.stale) Text("Dados de mercado desatualizados.", color = HubColors.Red, fontSize = 12.sp)
            }
        }
        Text("Controles", fontWeight = FontWeight.SemiBold)
        val running = s.run != null
        if (!running) {
            Button(onClick = { act("start") }, enabled = online && !busy, modifier = Modifier.fillMaxWidth().height(54.dp), colors = ButtonDefaults.buttonColors(containerColor = Color(0xFF15803D))) {
                Icon(Icons.Default.PlayArrow, null); Spacer(Modifier.width(6.dp)); Text("INICIAR MINERAÇÃO", fontWeight = FontWeight.Bold)
            }
        } else {
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                if (s.state == "paused") {
                    Button(onClick = { act("resume") }, enabled = online && !busy, modifier = Modifier.weight(1f)) { Text("Retomar") }
                } else {
                    OutlinedButton(onClick = { act("pause") }, enabled = online && !busy, modifier = Modifier.weight(1f)) { Text("Pausar") }
                }
                OutlinedButton(onClick = { confirm = "restart" }, enabled = online && !busy, modifier = Modifier.weight(1f)) { Text("Reiniciar") }
            }
            Button(onClick = { confirm = "stop" }, enabled = online && !busy, modifier = Modifier.fillMaxWidth(), colors = ButtonDefaults.buttonColors(containerColor = HubColors.Red)) { Text("Encerrar mineração") }
        }
        if (!online) Text("Se o computador estiver desligado, não é possível iniciar a mineração pelo celular.", color = HubColors.Muted, fontSize = 12.sp)
        ProfileRow(repo, s, online)
    }
    confirm?.let { c ->
        AlertDialog(
            onDismissRequest = { confirm = null },
            title = { Text(if (c == "stop") "Encerrar a mineração?" else "Reiniciar o minerador?") },
            text = { Text(if (c == "stop") "O minerador será fechado no computador e não reiniciará sozinho." else "O minerador será fechado e aberto novamente.") },
            confirmButton = { TextButton(onClick = { confirm = null; act(c) }) { Text("Confirmar") } },
            dismissButton = { TextButton(onClick = { confirm = null }) { Text("Cancelar") } },
        )
    }
}

fun reasonPt(r: String) = when (r) { "user" -> "pelo usuário"; "remote" -> "pelo celular"; "thermal" -> "temperatura"; "battery" -> "bateria"; else -> r }

@Composable
fun ProfileRow(repo: HubRepository, s: Snapshot, online: Boolean) {
    val scope = rememberCoroutineScope()
    var pending by remember { mutableStateOf<String?>(null) }
    Text("Perfil de desempenho", fontWeight = FontWeight.SemiBold)
    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        listOf("economico", "equilibrado", "desempenho").forEach { p ->
            FilterChip(
                selected = s.run?.profile == p,
                onClick = { pending = p },
                enabled = online,
                modifier = Modifier.weight(1f),
                label = {
                    Text(
                        profileLabel(p),
                        maxLines = 1,
                        fontSize = 12.sp,
                        softWrap = false,
                        modifier = Modifier.fillMaxWidth(),
                        textAlign = androidx.compose.ui.text.style.TextAlign.Center,
                    )
                },
            )
        }
    }
    pending?.let { p ->
        AlertDialog(
            onDismissRequest = { pending = null },
            title = { Text("Trocar para ${profileLabel(p)}?") },
            text = { Text("Se estiver minerando, o minerador será reiniciado para aplicar o novo perfil.") },
            confirmButton = { TextButton(onClick = { pending = null; scope.launch { repo.setProfile(p) } }) { Text("Trocar") } },
            dismissButton = { TextButton(onClick = { pending = null }) { Text("Cancelar") } },
        )
    }
}

// ------------------------------------------------------------------ gráficos

@Composable
fun LineChart(values: List<Double?>, color: Color, modifier: Modifier = Modifier) {
    val v = values.filterNotNull()
    Canvas(modifier.fillMaxWidth().height(140.dp)) {
        if (v.size < 2) return@Canvas
        val max = (v.maxOrNull() ?: 1.0).coerceAtLeast(1.0)
        val min = 0.0
        val step = size.width / (values.size - 1).coerceAtLeast(1)
        val path = Path()
        var started = false
        values.forEachIndexed { i, x ->
            if (x == null) return@forEachIndexed
            val px = i * step
            val py = size.height - ((x - min) / (max - min) * size.height).toFloat()
            if (!started) { path.moveTo(px, py); started = true } else path.lineTo(px, py)
        }
        drawLine(HubColors.Border, Offset(0f, size.height), Offset(size.width, size.height))
        drawPath(path, color, style = Stroke(width = 4f))
    }
}

@Composable
fun ChartsScreen(repo: HubRepository) {
    val pts by repo.points.collectAsState()
    val hist by repo.history.collectAsState()
    val scope = rememberCoroutineScope()
    LaunchedEffect(Unit) { repo.loadHistory(7) }
    Column(Modifier.fillMaxSize().systemBarsPadding().padding(16.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text("Gráficos", fontSize = 22.sp, fontWeight = FontWeight.Bold)
        ChartCard("Hashrate em tempo real", pts.map(Point::hashrate), HubColors.Blue, fmtHashrate(pts.lastOrNull()?.hashrate))
        ChartCard("Temperatura da CPU", pts.map(Point::temp), HubColors.Yellow, fmtTemp(pts.lastOrNull()?.temp))
        ChartCard("Uso da CPU (%)", pts.map(Point::cpu), HubColors.Green, "${(pts.lastOrNull()?.cpu ?: 0.0).toInt()}%")
        val h = hist
        if (h != null) {
            ChartCard("Hashrate médio por hora (7 dias)", h.hourly.map { it.avgHashrate }, HubColors.Blue, "${h.hourly.size} horas com dados")
            ChartCard("Disponibilidade (amostras por hora)", h.hourly.map { it.samples.toDouble() }, HubColors.Muted, "horas em que o PC minerou")
            HubCard(border = HubColors.Yellow.copy(alpha = 0.4f)) {
                Text("Estimativas por sessão (projeção)", color = HubColors.Yellow, fontSize = 12.sp, fontWeight = FontWeight.Bold)
                Text(fmtCoin(h.sessions.sumOf { it.estimatedCoin ?: 0.0 }), fontSize = 18.sp)
            }
            HubCard(border = HubColors.Green.copy(alpha = 0.4f)) {
                Text("Recompensas registradas pela pool", color = HubColors.Green, fontSize = 12.sp, fontWeight = FontWeight.Bold)
                if (h.payments.isEmpty()) Text("Nenhum pagamento registrado.", color = HubColors.Muted)
                h.payments.take(10).forEach { Text("${it.ts.take(10)} · ${fmtCoin(it.amount)}") }
            }
        }
        if (pts.isEmpty()) Text("Os gráficos em tempo real são preenchidos enquanto o app está aberto e o computador minera.", color = HubColors.Muted, fontSize = 12.sp)
        OutlinedButton(onClick = { scope.launch { repo.loadHistory(7) } }) { Text("Atualizar histórico") }
    }
}

@Composable
fun ChartCard(title: String, values: List<Double?>, color: Color, current: String) {
    HubCard {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(title, fontWeight = FontWeight.SemiBold)
            Text(current, color = HubColors.Muted)
        }
        Spacer(Modifier.height(8.dp))
        if (values.count { it != null } < 2) Text("Sem dados suficientes.", color = HubColors.Muted, fontSize = 12.sp) else LineChart(values, color)
    }
}

// ------------------------------------------------------------------ histórico

@Composable
fun HistoryScreen(repo: HubRepository) {
    val hist by repo.history.collectAsState()
    var days by remember { mutableIntStateOf(7) }
    LaunchedEffect(days) { repo.loadHistory(days) }
    Column(Modifier.fillMaxSize().systemBarsPadding().padding(16.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text("Histórico", fontSize = 22.sp, fontWeight = FontWeight.Bold)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            listOf(1, 7, 30).forEach { d -> FilterChip(selected = days == d, onClick = { days = d }, label = { Text(if (d == 1) "24 h" else "$d dias") }) }
        }
        val h = hist
        if (h == null) Text("Carregando…", color = HubColors.Muted)
        h?.sessions?.forEach { s ->
            HubCard {
                Text(s.startedAt.replace("T", " ").take(16), fontWeight = FontWeight.SemiBold)
                Text("${s.poolHost} · ${fmtHashrate(s.avgHashrate)} médio · ${s.sharesAccepted} shares", color = HubColors.Muted, fontSize = 13.sp)
                Text("Estimado: ${fmtCoin(s.estimatedCoin)} · ${s.endReason ?: if (s.endedAt == null) "em andamento" else ""}", color = HubColors.Muted, fontSize = 12.sp)
            }
        }
        if (h != null && h.events.isNotEmpty()) {
            Text("Eventos", fontWeight = FontWeight.SemiBold)
            h.events.take(30).forEach { e ->
                Text("${e.ts.replace("T", " ").take(16)} — ${e.message}", fontSize = 12.sp, color = if (e.level == "error") HubColors.Red else HubColors.Muted)
            }
        }
    }
}

// ------------------------------------------------------------------ ajustes

@Composable
fun SettingsScreen(repo: HubRepository) {
    val paired by repo.paired.collectAsState()
    val scope = rememberCoroutineScope()
    var prefs by remember { mutableStateOf(repo.store.notifyPrefs()) }
    var confirm by remember { mutableStateOf(false) }
    var remoteSettings by remember { mutableStateOf<String?>(null) }
    fun set(p: com.cryptominerhub.mobile.core.NotifyPrefs) { prefs = p; repo.store.saveNotifyPrefs(p) }
    Column(Modifier.fillMaxSize().systemBarsPadding().padding(16.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text("Ajustes", fontSize = 22.sp, fontWeight = FontWeight.Bold)
        HubCard {
            Text("Computador pareado", fontWeight = FontWeight.SemiBold)
            Text(paired?.name ?: "—")
            Text("Endereços: ${paired?.hosts?.joinToString() ?: "—"} · porta ${paired?.port}", color = HubColors.Muted, fontSize = 12.sp)
            Text("Certificado: ${paired?.fingerprint?.take(24)}…", color = HubColors.Muted, fontSize = 12.sp)
        }
        HubCard {
            Text("Notificações", fontWeight = FontWeight.SemiBold)
            Toggle("Mineração começou", prefs.started) { set(prefs.copy(started = it)) }
            Toggle("Mineração parou", prefs.stopped) { set(prefs.copy(stopped = it)) }
            Toggle("Pool desconectou", prefs.poolDisconnected) { set(prefs.copy(poolDisconnected = it)) }
            Toggle("Computador perdeu conexão", prefs.desktopOffline) { set(prefs.copy(desktopOffline = it)) }
            Toggle("Superaquecimento", prefs.overheat) { set(prefs.copy(overheat = it)) }
            Toggle("Erro do minerador", prefs.minerError) { set(prefs.copy(minerError = it)) }
            Toggle("Queda de desempenho", prefs.hashrateDrop) { set(prefs.copy(hashrateDrop = it)) }
            Toggle("Atualização disponível", prefs.update) { set(prefs.copy(update = it)) }
            Text("Com o app fechado, o Android permite verificar no máximo a cada 15 minutos.", color = HubColors.Muted, fontSize = 12.sp)
        }
        OutlinedButton(onClick = { scope.launch { remoteSettings = repo.settingsJson().getOrElse { it.message } } }) { Text("Consultar configurações do computador") }
        remoteSettings?.let { Text(it, fontSize = 11.sp, color = HubColors.Muted) }
        Button(onClick = { confirm = true }, colors = ButtonDefaults.buttonColors(containerColor = HubColors.Red), modifier = Modifier.fillMaxWidth()) { Text("Desfazer pareamento") }
        Text("CryptoMiner Hub Mobile 1.0.0 — somente monitoramento e controle remoto. Nenhuma mineração é feita no celular.", color = HubColors.Muted, fontSize = 12.sp)
    }
    if (confirm) {
        AlertDialog(
            onDismissRequest = { confirm = false },
            title = { Text("Desfazer pareamento?") },
            text = { Text("Este celular deixará de controlar o computador. Para voltar, será preciso escanear um novo QR Code.") },
            confirmButton = { TextButton(onClick = { confirm = false; scope.launch { repo.unpair() } }) { Text("Desfazer") } },
            dismissButton = { TextButton(onClick = { confirm = false }) { Text("Cancelar") } },
        )
    }
}

@Composable
fun Toggle(label: String, value: Boolean, onChange: (Boolean) -> Unit) {
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
        Text(label)
        Switch(checked = value, onCheckedChange = onChange)
    }
}
