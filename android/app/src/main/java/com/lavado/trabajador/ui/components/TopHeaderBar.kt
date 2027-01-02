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
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.LocalCarWash
import androidx.compose.material.icons.filled.QrCodeScanner
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.lavado.trabajador.data.ServerPrefs
import com.lavado.trabajador.ui.LavaTheme

private enum class SupervisorDialogStep {
    Hidden,
    CreateInitialPin,
    VerifyPin,
    UnlockedConfig,
    QrScanner
}

@Suppress("DEPRECATION")
@Composable
fun TopHeaderBar(
    pendingUploadsCount: Int,
    onSyncRequested: () -> Unit
) {
    val context = LocalContext.current
    var dialogStep by remember { mutableStateOf(SupervisorDialogStep.Hidden) }
    var enrollmentRefreshTick by remember { mutableIntStateOf(0) }

    val isEnrolled = remember(enrollmentRefreshTick) {
        ServerPrefs.isDeviceEnrolled(context)
    }
    val deviceName = remember(enrollmentRefreshTick) {
        ServerPrefs.getDeviceName(context)
    }

    fun openProtectedSettings() {
        dialogStep = if (ServerPrefs.hasSupervisorPin(context)) {
            SupervisorDialogStep.VerifyPin
        } else {
            SupervisorDialogStep.CreateInitialPin
        }
    }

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
                    .clickable { openProtectedSettings() },
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    imageVector = Icons.Default.LocalCarWash,
                    contentDescription = "Configuración protegida",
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
                val subtitle = when {
                    !isEnrolled -> "Sin vincular · Solicita QR al supervisor"
                    pendingUploadsCount > 0 -> "${deviceName ?: "Patio Norte"} · $pendingUploadsCount pendientes de red"
                    else -> "${deviceName ?: "Patio Norte"} · Turno activo"
                }
                Text(
                    text = subtitle,
                    fontSize = 13.sp,
                    color = if (!isEnrolled || pendingUploadsCount > 0) LavaTheme.Terracotta else LavaTheme.TextSecondary,
                    modifier = Modifier.clickable {
                        if (!isEnrolled) openProtectedSettings() else onSyncRequested()
                    }
                )
            }
        }

        Box(
            modifier = Modifier
                .clip(RoundedCornerShape(50))
                .background(LavaTheme.PeachSoft)
                .clickable { openProtectedSettings() }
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

    // A4: Paso 1A — Crear PIN de supervisor en la configuración inicial del equipo
    if (dialogStep == SupervisorDialogStep.CreateInitialPin) {
        var newPin by remember { mutableStateOf("") }
        var confirmPin by remember { mutableStateOf("") }
        var pinError by remember { mutableStateOf<String?>(null) }

        AlertDialog(
            onDismissRequest = { dialogStep = SupervisorDialogStep.Hidden },
            title = { Text("Crear PIN de supervisor") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Text(
                        text = "Establece un PIN numérico (4 a 8 dígitos) para impedir que terceros modifiquen la dirección HTTPS o vinculación del equipo.",
                        fontSize = 13.sp,
                        color = LavaTheme.TextSecondary
                    )
                    OutlinedTextField(
                        value = newPin,
                        onValueChange = { newPin = it.filter(Char::isDigit).take(8) },
                        label = { Text("Nuevo PIN (4-8 dígitos)") },
                        visualTransformation = PasswordVisualTransformation(),
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.NumberPassword),
                        singleLine = true
                    )
                    OutlinedTextField(
                        value = confirmPin,
                        onValueChange = { confirmPin = it.filter(Char::isDigit).take(8) },
                        label = { Text("Confirmar PIN") },
                        visualTransformation = PasswordVisualTransformation(),
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.NumberPassword),
                        singleLine = true
                    )
                    if (pinError != null) {
                        Text(pinError!!, fontSize = 12.5.sp, color = Color.Red)
                    }
                }
            },
            confirmButton = {
                Button(
                    onClick = {
                        when {
                            newPin.length !in 4..8 -> pinError = "El PIN debe tener entre 4 y 8 dígitos"
                            newPin != confirmPin -> pinError = "Los PIN no coinciden"
                            ServerPrefs.setSupervisorPin(context, newPin) -> {
                                dialogStep = SupervisorDialogStep.UnlockedConfig
                            }
                            else -> pinError = "No se pudo guardar el PIN"
                        }
                    },
                    colors = ButtonDefaults.buttonColors(containerColor = LavaTheme.Terracotta)
                ) {
                    Text("Guardar PIN")
                }
            },
            dismissButton = {
                TextButton(onClick = { dialogStep = SupervisorDialogStep.Hidden }) {
                    Text("Cancelar", color = LavaTheme.TextSecondary)
                }
            }
        )
    }

    // A4: Paso 1B — Verificar PIN de supervisor antes de abrir ajustes
    if (dialogStep == SupervisorDialogStep.VerifyPin) {
        var enteredPin by remember { mutableStateOf("") }
        var errorMsg by remember { mutableStateOf<String?>(null) }

        AlertDialog(
            onDismissRequest = { dialogStep = SupervisorDialogStep.Hidden },
            title = { Text("Acceso de supervisor") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Text(
                        text = "Ingresa el PIN de supervisor para modificar la conexión o vincular el dispositivo.",
                        fontSize = 13.sp,
                        color = LavaTheme.TextSecondary
                    )
                    OutlinedTextField(
                        value = enteredPin,
                        onValueChange = { enteredPin = it.filter(Char::isDigit).take(8) },
                        label = { Text("PIN de supervisor") },
                        visualTransformation = PasswordVisualTransformation(),
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.NumberPassword),
                        singleLine = true
                    )
                    if (errorMsg != null) {
                        Text(errorMsg!!, fontSize = 12.5.sp, color = Color.Red)
                    }
                }
            },
            confirmButton = {
                Button(
                    onClick = {
                        val lockSecs = ServerPrefs.getPinLockRemainingSeconds(context)
                        if (lockSecs > 0L) {
                            errorMsg = "Demasiados intentos. Espera ${lockSecs}s."
                        } else if (ServerPrefs.verifySupervisorPin(context, enteredPin)) {
                            dialogStep = SupervisorDialogStep.UnlockedConfig
                        } else {
                            val afterLock = ServerPrefs.getPinLockRemainingSeconds(context)
                            errorMsg = if (afterLock > 0L) {
                                "Bloqueado temporalmente por 60 segundos."
                            } else {
                                "PIN incorrecto"
                            }
                        }
                    },
                    colors = ButtonDefaults.buttonColors(containerColor = LavaTheme.Terracotta)
                ) {
                    Text("Desbloquear")
                }
            },
            dismissButton = {
                TextButton(onClick = { dialogStep = SupervisorDialogStep.Hidden }) {
                    Text("Cancelar", color = LavaTheme.TextSecondary)
                }
            }
        )
    }

    // Paso 2 — Configuración HTTPS + Vinculación QR (Keystore EncryptedSharedPreferences)
    if (dialogStep == SupervisorDialogStep.UnlockedConfig) {
        var url by remember(enrollmentRefreshTick) {
            mutableStateOf(ServerPrefs.getServerUrl(context))
        }
        var statusMsg by remember { mutableStateOf<String?>(null) }
        var errorMsg by remember { mutableStateOf<String?>(null) }

        AlertDialog(
            onDismissRequest = { dialogStep = SupervisorDialogStep.Hidden },
            title = { Text("Conexión segura HTTPS") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Text(
                        text = if (isEnrolled) {
                            "Estado: Vinculado como «${deviceName ?: "Celular activo"}» (llave cifrada en Android Keystore)"
                        } else {
                            "Estado: Sin vincular. Escanea el código QR desde el iPhone del encargado."
                        },
                        fontSize = 12.5.sp,
                        fontWeight = FontWeight.SemiBold,
                        color = if (isEnrolled) LavaTheme.TextPrimary else LavaTheme.Terracotta
                    )

                    OutlinedButton(
                        onClick = { dialogStep = SupervisorDialogStep.QrScanner },
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Icon(
                            imageVector = Icons.Default.QrCodeScanner,
                            contentDescription = null,
                            tint = LavaTheme.Terracotta,
                            modifier = Modifier.padding(end = 8.dp)
                        )
                        Text("Escanear QR de alta", color = LavaTheme.Terracotta, fontWeight = FontWeight.Bold)
                    }

                    OutlinedTextField(
                        value = url,
                        onValueChange = { url = it },
                        label = { Text("URL HTTPS del Servidor (Caddy/Nginx)") },
                        singleLine = true
                    )

                    if (statusMsg != null) {
                        Text(statusMsg!!, fontSize = 12.5.sp, color = LavaTheme.DoneText)
                    }
                    if (errorMsg != null) {
                        Text(errorMsg!!, fontSize = 12.5.sp, color = Color.Red)
                    }
                }
            },
            confirmButton = {
                Button(
                    onClick = {
                        if (ServerPrefs.setServerUrl(context, url)) {
                            enrollmentRefreshTick++
                            onSyncRequested()
                            dialogStep = SupervisorDialogStep.Hidden
                        } else {
                            errorMsg = "Por seguridad la URL debe iniciar con https://"
                        }
                    },
                    colors = ButtonDefaults.buttonColors(containerColor = LavaTheme.Terracotta)
                ) {
                    Text("Guardar")
                }
            },
            dismissButton = {
                TextButton(onClick = { dialogStep = SupervisorDialogStep.Hidden }) {
                    Text("Cerrar", color = LavaTheme.TextSecondary)
                }
            }
        )
    }

    if (dialogStep == SupervisorDialogStep.QrScanner) {
        QrScannerDialog(
            onQrScanned = { qrJson ->
                ServerPrefs.applyQrPairingPayload(context, qrJson)
                    .onSuccess {
                        enrollmentRefreshTick++
                        onSyncRequested()
                        dialogStep = SupervisorDialogStep.Hidden
                    }
                    .onFailure {
                        dialogStep = SupervisorDialogStep.UnlockedConfig
                    }
            },
            onDismiss = { dialogStep = SupervisorDialogStep.UnlockedConfig }
        )
    }
}
