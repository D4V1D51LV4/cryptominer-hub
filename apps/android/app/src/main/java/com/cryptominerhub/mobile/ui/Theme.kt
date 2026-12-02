package com.cryptominerhub.mobile.ui

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

object HubColors {
    val Bg = Color(0xFF0D1219)
    val Surface = Color(0xFF161E29)
    val Surface2 = Color(0xFF1C2633)
    val Border = Color(0xFF263345)
    val Text = Color(0xFFE6EDF3)
    val Muted = Color(0xFF8B98A9)
    val Blue = Color(0xFF3B82F6)
    val Green = Color(0xFF22C55E)
    val Yellow = Color(0xFFEAB308)
    val Red = Color(0xFFEF4444)
}

@Composable
fun HubTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = darkColorScheme(
            primary = HubColors.Blue,
            onPrimary = Color.White,
            onSecondary = Color.White,
            onError = Color.White,
            secondary = HubColors.Green,
            tertiary = HubColors.Yellow,
            error = HubColors.Red,
            background = HubColors.Bg,
            surface = HubColors.Surface,
            surfaceVariant = HubColors.Surface2,
            onBackground = HubColors.Text,
            onSurface = HubColors.Text,
            onSurfaceVariant = HubColors.Muted,
            outline = HubColors.Border,
        ),
        content = content,
    )
}
