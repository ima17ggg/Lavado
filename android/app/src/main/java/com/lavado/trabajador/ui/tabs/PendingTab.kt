package com.lavado.trabajador.ui.tabs

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.outlined.PhotoCamera
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil3.compose.AsyncImage
import com.lavado.trabajador.data.WashWithPhotos
import com.lavado.trabajador.ui.LavaTheme
import com.lavado.trabajador.ui.components.StatusPill
import java.io.File

@Composable
fun WashDetailScreen(
    item: WashWithPhotos,
    onFinishTruck: () -> Unit,
    onBack: () -> Unit
) {
    val isCompleted = item.wash.status == "COMPLETED"
    val beforePath = item.beforePhotos.firstOrNull()?.localPath
    val afterPath = item.afterPhotos.lastOrNull()?.localPath
    val entryTime = LavaTheme.formatTime24h(item.wash.createdAtIso)

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(LavaTheme.BgCream)
            .statusBarsPadding()
            .padding(horizontal = 18.dp, vertical = 12.dp)
    ) {
        // Barra superior: Atrás | TR-094 | Badge Pendiente/Completado
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(14.dp)
            ) {
                Box(
                    modifier = Modifier
                        .size(42.dp)
                        .clip(CircleShape)
                        .background(LavaTheme.CardWhite)
                        .border(1.dp, LavaTheme.BorderWarm, CircleShape)
                        .clickable(onClick = onBack),
                    contentAlignment = Alignment.Center
                ) {
                    Icon(
                        imageVector = Icons.AutoMirrored.Filled.ArrowBack,
                        contentDescription = "Volver",
                        tint = LavaTheme.TextPrimary
                    )
                }

                Text(
                    text = item.wash.truckNumber,
                    fontSize = 22.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace,
                    color = LavaTheme.TextPrimary
                )
            }

            StatusPill(isCompleted = isCompleted)
        }

        Column(
            modifier = Modifier
                .weight(1f)
                .verticalScroll(rememberScrollState())
                .padding(top = 18.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp)
        ) {
            // Tarjeta Foto del antes + hora de entrada
            Card(
                modifier = Modifier.fillMaxWidth(),
                shape = RoundedCornerShape(20.dp),
                colors = CardDefaults.cardColors(containerColor = LavaTheme.CardWhite),
                border = BorderStroke(1.dp, LavaTheme.BorderWarm)
            ) {
                Column {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(250.dp)
                            .background(LavaTheme.PeachSoft)
                    ) {
                        if (beforePath != null) {
                            AsyncImage(
                                model = File(beforePath),
                                contentDescription = "Foto del antes",
                                contentScale = ContentScale.Crop,
                                modifier = Modifier.fillMaxSize()
                            )
                        }

                        Box(
                            modifier = Modifier
                                .padding(12.dp)
                                .clip(RoundedCornerShape(50))
                                .background(Color.Black.copy(alpha = 0.55f))
                                .padding(horizontal = 12.dp, vertical = 5.dp)
                                .align(Alignment.TopStart)
                        ) {
                            Text(
                                text = "Foto del antes",
                                color = Color.White,
                                fontSize = 12.sp,
                                fontWeight = FontWeight.SemiBold
                            )
                        }
                    }

                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 16.dp, vertical = 14.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(
                            text = "Registrado en entrada",
                            fontSize = 14.sp,
                            color = LavaTheme.TextSecondary
                        )
                        Text(
                            text = "Hoy · $entryTime",
                            fontSize = 14.sp,
                            fontWeight = FontWeight.Bold,
                            fontFamily = FontFamily.Monospace,
                            color = LavaTheme.TextPrimary
                        )
                    }
                }
            }

            // Si ya está completado, mostrar también la Foto del después
            if (isCompleted && afterPath != null) {
                val exitTime = LavaTheme.formatTime24h(item.wash.completedAtIso)
                Card(
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(20.dp),
                    colors = CardDefaults.cardColors(containerColor = LavaTheme.CardWhite),
                    border = BorderStroke(1.dp, LavaTheme.BorderWarm)
                ) {
                    Column {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(250.dp)
                                .background(LavaTheme.PeachSoft)
                        ) {
                            AsyncImage(
                                model = File(afterPath),
                                contentDescription = "Foto del después",
                                contentScale = ContentScale.Crop,
                                modifier = Modifier.fillMaxSize()
                            )

                            Box(
                                modifier = Modifier
                                    .padding(12.dp)
                                    .clip(RoundedCornerShape(50))
                                    .background(Color.Black.copy(alpha = 0.55f))
                                    .padding(horizontal = 12.dp, vertical = 5.dp)
                                    .align(Alignment.TopStart)
                            ) {
                                Text(
                                    text = "Foto del después",
                                    color = Color.White,
                                    fontSize = 12.sp,
                                    fontWeight = FontWeight.SemiBold
                                )
                            }
                        }

                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 16.dp, vertical = 14.dp),
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Text("Terminado", fontSize = 14.sp, color = LavaTheme.TextSecondary)
                            Text(
                                text = "Hoy · $exitTime",
                                fontSize = 14.sp,
                                fontWeight = FontWeight.Bold,
                                fontFamily = FontFamily.Monospace,
                                color = LavaTheme.TextPrimary
                            )
                        }
                    }
                }
            }

            // Tarjeta Detalles del lavado
            Card(
                modifier = Modifier.fillMaxWidth(),
                shape = RoundedCornerShape(20.dp),
                colors = CardDefaults.cardColors(containerColor = LavaTheme.CardWhite),
                border = BorderStroke(1.dp, LavaTheme.BorderWarm)
            ) {
                Column(
                    modifier = Modifier.padding(18.dp),
                    verticalArrangement = Arrangement.spacedBy(14.dp)
                ) {
                    Text(
                        text = "Detalles del lavado",
                        fontSize = 17.sp,
                        fontWeight = FontWeight.Bold,
                        color = LavaTheme.TextPrimary
                    )

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text("Lavado interior", fontSize = 14.sp, color = LavaTheme.TextSecondary)

                        if (item.wash.interiorWash) {
                            Box(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(50))
                                    .background(LavaTheme.InteriorBg)
                                    .padding(horizontal = 12.dp, vertical = 4.dp)
                            ) {
                                Text(
                                    text = "Sí, incluido",
                                    fontSize = 12.5.sp,
                                    fontWeight = FontWeight.Bold,
                                    color = LavaTheme.InteriorText
                                )
                            }
                        } else {
                            Text(
                                text = "No, solo exterior",
                                fontSize = 14.sp,
                                fontWeight = FontWeight.SemiBold,
                                color = LavaTheme.TextPrimary
                            )
                        }
                    }

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text("Unidad", fontSize = 14.sp, color = LavaTheme.TextSecondary)
                        Text(
                            text = item.wash.truckNumber,
                            fontSize = 15.sp,
                            fontWeight = FontWeight.Bold,
                            fontFamily = FontFamily.Monospace,
                            color = LavaTheme.TextPrimary
                        )
                    }
                }
            }
        }

        if (!isCompleted) {
            Button(
                onClick = onFinishTruck,
                shape = RoundedCornerShape(50),
                colors = ButtonDefaults.buttonColors(containerColor = LavaTheme.Terracotta),
                modifier = Modifier
                    .fillMaxWidth()
                    .height(54.dp)
            ) {
                Icon(
                    imageVector = Icons.Outlined.PhotoCamera,
                    contentDescription = null,
                    tint = Color.White,
                    modifier = Modifier.size(20.dp)
                )
                Spacer(Modifier.width(8.dp))
                Text(
                    text = "Terminar camión",
                    fontSize = 16.sp,
                    fontWeight = FontWeight.Bold,
                    color = Color.White
                )
            }
        }
    }
}