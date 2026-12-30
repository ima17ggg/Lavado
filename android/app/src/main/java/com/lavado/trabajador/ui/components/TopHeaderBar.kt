package com.lavado.trabajador.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.LocalCarWash
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.lavado.trabajador.data.ServerPrefs
import com.lavado.trabajador.ui.LavaTheme

@Composable
fun TopHeaderBar(
    pendingUploadsCount: Int,
    onSyncRequested: () -> Unit
) {
    val context = LocalContext.current
    var showServerDialog by remember { mutableStateOf(false) }

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(top = 8.dp, bottom = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            Box(
                modifier = Modifier
                    .size(44.dp)
                    .clip(RoundedCornerShape(12.dp))
                    .background(LavaTheme.Terracotta)
                    .clickable { showServerDialog = true },
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    imageVector = Icons.Default.LocalCarWash,
                    contentDescription = "Configurar servidor",
                    tint = Color.White,
                    modifier = Modifier.size(24.dp)
                )
            }

            Column {
                Text(
                    text = "LavaFlota",
                    fontSize = 22.sp,
                    fontWeight = FontWeight.Bold,
                    color = LavaTheme.TextPrimary
                )
                val subtitle = if (pendingUploadsCount == 0) {
                    "Patio Norte · Turno 1"
                } else {
                    "Patio Norte · $pendingUploadsCount pendientes de red"
                }
                Text(
                    text = subtitle,
                    fontSize = 13.sp,
                    color = if (pendingUploadsCount == 0) LavaTheme.TextSecondary else LavaTheme.Terracotta,
                    modifier = Modifier.clickable { onSyncRequested() }
                )
            }
        }

        Box(
            modifier = Modifier
                .clip(RoundedCornerShape(50))
                .background(LavaTheme.PeachSoft)
                .clickable { showServerDialog = true }
                .padding(horizontal = 14.dp, vertical = 6.dp)
        ) {
            Text(
                text = "Hoy",
                fontSize = 13.sp,
                fontWeight = FontWeight.SemiBold,
                color = LavaTheme.TextPrimary
            )
        }
    }

    if (showServerDialog) {
        var url by remember { mutableStateOf(ServerPrefs.getServerUrl(context)) }
        var apiKey by remember { mutableStateOf(ServerPrefs.getWorkerApiKey(context)) }

        AlertDialog(
            onDismissRequest = { showServerDialog = false },
            title = { Text("Conexión al servidor") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    OutlinedTextField(
                        value = url,
                        onValueChange = { url = it },
                        label = { Text("URL Servidor Rust") },
                        singleLine = true
                    )
                    OutlinedTextField(
                        value = apiKey,
                        onValueChange = { apiKey = it },
                        label = { Text("X-Worker-Api-Key (opcional)") },
                        singleLine = true
                    )
                }
            },
            confirmButton = {
                Button(
                    onClick = {
                        ServerPrefs.setServerUrl(context, url)
                        ServerPrefs.setWorkerApiKey(context, apiKey)
                        onSyncRequested()
                        showServerDialog = false
                    },
                    colors = ButtonDefaults.buttonColors(containerColor = LavaTheme.Terracotta)
                ) {
                    Text("Guardar")
                }
            },
            dismissButton = {
                TextButton(onClick = { showServerDialog = false }) {
                    Text("Cancelar", color = LavaTheme.TextSecondary)
                }
            }
        )
    }
}