package com.lavado.trabajador.ui

import androidx.compose.ui.graphics.Color
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter

object LavaTheme {
    val BgCream = Color(0xFFFDF9F6)
    val CardWhite      = Color(0xFFFFFFFF)
    val BorderWarm     = Color(0xFFEDE3DC)

    val Terracotta     = Color(0xFF9E2F00)
    val PeachSoft      = Color(0xFFFAEAE4)
    val PeachBorder    = Color(0xFFF2D6CB)

    val TextPrimary    = Color(0xFF1F1612)
    val TextSecondary  = Color(0xFF73625A)

    val PendingBg      = Color(0xFFFDF3C7)
    val PendingText    = Color(0xFF8F5B00)

    val DoneBg         = Color(0xFFDCFCE7)
    val DoneText       = Color(0xFF15803D)

    val InteriorBg     = Color(0xFFD6EAFF)
    val InteriorText   = Color(0xFF0B4F8A)

    val CameraDarkBg   = Color(0xFF221915)

    private val timeFormatter = DateTimeFormatter.ofPattern("HH:mm")

    fun formatTime24h(isoString: String?): String {
        if (isoString.isNullOrBlank()) return "--:--"
        return try {
            Instant.parse(isoString).atZone(ZoneId.systemDefault()).format(timeFormatter)
        }
        catch (_: Exception) {
            "--:--"
        }
    }
}