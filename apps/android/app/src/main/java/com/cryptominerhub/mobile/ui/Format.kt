package com.cryptominerhub.mobile.ui

import java.text.NumberFormat
import java.util.Currency
import java.util.Locale

private val BR = Locale.forLanguageTag("pt-BR")

fun fmtHashrate(h: Double?): String {
    if (h == null || h.isNaN()) return "—"
    val units = listOf("H/s", "kH/s", "MH/s", "GH/s")
    var v = h
    var i = 0
    while (v >= 1000 && i < units.size - 1) { v /= 1000; i++ }
    return String.format(BR, if (v < 10) "%.2f %s" else "%.1f %s", v, units[i])
}

fun fmtMoney(v: Double?, currency: String): String {
    if (v == null) return "—"
    val f = NumberFormat.getCurrencyInstance(BR)
    runCatching { f.currency = Currency.getInstance(currency) }
    f.maximumFractionDigits = if (kotlin.math.abs(v) in 0.0000001..0.1) 4 else 2
    return f.format(v)
}

fun fmtCoin(v: Double?, symbol: String = "XMR"): String =
    if (v == null) "—" else String.format(BR, "%.8f %s", v, symbol)

fun fmtDuration(s: Long): String {
    val h = s / 3600
    val m = (s % 3600) / 60
    return when {
        h >= 24 -> "${h / 24} d ${h % 24} h"
        h > 0 -> "$h h $m min"
        else -> "$m min ${s % 60} s"
    }
}

fun fmtTemp(c: Double?): String = if (c == null) "indisponível" else String.format(BR, "%.0f °C", c)

fun profileLabel(p: String): String = when (p) {
    "economico" -> "Econômico"
    "equilibrado" -> "Equilibrado"
    "desempenho" -> "Desempenho"
    "personalizado" -> "Personalizado"
    else -> p
}
