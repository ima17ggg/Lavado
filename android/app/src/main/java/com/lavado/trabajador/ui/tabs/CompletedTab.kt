package com.lavado.trabajador.ui.tabs

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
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
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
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
import java.io.File

@Composable
fun FinalReviewScreen(
    item: WashWithPhotos,
    afterPhotoFile: File,
    onRejectAndRetake: () -> Unit,
    onConfirmComplete: () -> Unit
) {
    val beforePath = item.beforePhotos.firstOrNull()?.localPath
    val beforeTime = LavaTheme.formatTime24h(item.wash.createdAtIso)

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(LavaTheme.BgCream)
            .statusBarsPadding()
            .padding(horizontal = 18.dp, vertical = 14.dp)
    ) {
        // Encabezado: Revisión final | TR-094
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(
                text = "Revisión final",
                fontSize = 24.sp,
                fontWeight = FontWeight.Bold,
                color = LavaTheme.TextPrimary
            )
            Text(
                text = item.wash.truckNumber,
                fontSize = 16.sp,
                fontFamily = FontFamily.Monospace,
                fontWeight = FontWeight.Medium,
                color = LavaTheme.TextSecondary
            )
        }

        Spacer(Modifier.height(16.dp))

        // Foto después grande
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(255.dp)
                .clip(RoundedCornerShape(20.dp))
                .background(LavaTheme.PeachSoft)
        ) {
            AsyncImage(
                model = afterPhotoFile,
                contentDescription = "Foto después",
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
                    text = "Foto después",
                    color = Color.White,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.SemiBold
                )
            }
        }

        Spacer(Modifier.height(14.dp))

        // Tarjeta durazno comparativa con la Foto del antes
        Card(
            modifier = Modifier.fillMaxWidth(),
            shape = RoundedCornerShape(16.dp),
            colors = CardDefaults.cardColors(containerColor = LavaTheme.PeachSoft),
            border = BorderStroke(1.dp, LavaTheme.PeachBorder)
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                Box(
                    modifier = Modifier
                        .size(58.dp)
                        .clip(RoundedCornerShape(10.dp))
                        .background(LavaTheme.CardWhite)
                ) {
                    if (beforePath != null) {
                        AsyncImage(
                            model = File(beforePath),
                            contentDescription = "Miniatura antes",
                            contentScale = ContentScale.Crop,
                            modifier = Modifier.fillMaxSize()
                        )
                    }
                }

                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text(
                        text = "Foto del antes ($beforeTime)",
                        fontSize = 13.5.sp,
                        fontWeight = FontWeight.Bold,
                        color = LavaTheme.TextPrimary
                    )
                    Text(
                        text = "Compara el resultado antes de confirmar.",
                        fontSize = 13.sp,
                        color = LavaTheme.TextSecondary
                    )
                }
            }
        }

        Spacer(Modifier.weight(1f))

        // Tarjeta inferior ¿Está terminado? No / Sí
        Card(
            modifier = Modifier.fillMaxWidth(),
            shape = RoundedCornerShape(22.dp),
            colors = CardDefaults.cardColors(containerColor = LavaTheme.CardWhite),
            border = BorderStroke(1.dp, LavaTheme.BorderWarm),
            elevation = CardDefaults.cardElevation(defaultElevation = 3.dp)
        ) {
            Column(
                modifier = Modifier.padding(18.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Text(
                    text = "¿Está terminado?",
                    fontSize = 20.sp,
                    fontWeight = FontWeight.Bold,
                    color = LavaTheme.TextPrimary
                )
                Text(
                    text = "Si confirmas que sí, se marcará como completado. Si no, volverás a tomar la foto.",
                    fontSize = 13.5.sp,
                    color = LavaTheme.TextSecondary
                )

                Spacer(Modifier.height(4.dp))

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(12.dp)
                ) {
                    Button(
                        onClick = onRejectAndRetake,
                        shape = RoundedCornerShape(50),
                        colors = ButtonDefaults.buttonColors(containerColor = LavaTheme.PeachSoft),
                        border = BorderStroke(1.dp, LavaTheme.PeachBorder),
                        modifier = Modifier
                            .weight(1f)
                            .height(48.dp)
                    ) {
                        Text(
                            text = "No",
                            fontSize = 15.sp,
                            fontWeight = FontWeight.Bold,
                            color = LavaTheme.TextPrimary
                        )
                    }

                    Button(
                        onClick = onConfirmComplete,
                        shape = RoundedCornerShape(50),
                        colors = ButtonDefaults.buttonColors(containerColor = LavaTheme.Terracotta),
                        modifier = Modifier
                            .weight(1f)
                            .height(48.dp)
                    ) {
                        Text(
                            text = "Sí",
                            fontSize = 15.sp,
                            fontWeight = FontWeight.Bold,
                            color = Color.White
                        )
                    }
                }
            }
        }
    }
}