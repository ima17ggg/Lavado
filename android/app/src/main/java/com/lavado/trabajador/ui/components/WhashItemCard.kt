package com.lavado.trabajador.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ChevronRight
import androidx.compose.material.icons.outlined.CheckCircle
import androidx.compose.material.icons.outlined.Schedule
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
import java.io.File

@Composable
fun KpiSummaryRow(
    pendingCount: Int,
    completedCount: Int
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        Card(
            modifier = Modifier.weight(1f),
            shape = RoundedCornerShape(18.dp),
            colors = CardDefaults.cardColors(containerColor = LavaTheme.CardWhite),
            border = BorderStroke(1.dp, LavaTheme.BorderWarm)
        ) {
            Column(modifier = Modifier.padding(16.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text("Pendientes", fontSize = 13.sp, color = LavaTheme.TextSecondary)
                    Icon(
                        imageVector = Icons.Outlined.Schedule,
                        contentDescription = null,
                        tint = LavaTheme.Terracotta,
                        modifier = Modifier.size(20.dp)
                    )
                }
                Spacer(Modifier.height(10.dp))
                Text(
                    text = "$pendingCount",
                    fontSize = 30.sp,
                    fontWeight = FontWeight.Bold,
                    color = LavaTheme.TextPrimary
                )
            }
        }

        Card(
            modifier = Modifier.weight(1f),
            shape = RoundedCornerShape(18.dp),
            colors = CardDefaults.cardColors(containerColor = LavaTheme.CardWhite),
            border = BorderStroke(1.dp, LavaTheme.BorderWarm)
        ) {
            Column(modifier = Modifier.padding(16.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text("Completados", fontSize = 13.sp, color = LavaTheme.TextSecondary)
                    Icon(
                        imageVector = Icons.Outlined.CheckCircle,
                        contentDescription = null,
                        tint = LavaTheme.DoneText,
                        modifier = Modifier.size(20.dp)
                    )
                }
                Spacer(Modifier.height(10.dp))
                Text(
                    text = "$completedCount",
                    fontSize = 30.sp,
                    fontWeight = FontWeight.Bold,
                    color = LavaTheme.TextPrimary
                )
            }
        }
    }
}

@Composable
fun SegmentedWashTabs(
    selectedTab: Int,
    pendingCount: Int,
    completedCount: Int,
    onSelectTab: (Int) -> Unit
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(50))
            .background(LavaTheme.PeachSoft)
            .padding(4.dp)
    ) {
        SegmentTabButton(
            title = "Pendientes",
            count = pendingCount,
            selected = selectedTab == 0,
            countHighlightColor = LavaTheme.Terracotta,
            onClick = { onSelectTab(0) },
            modifier = Modifier.weight(1f)
        )
        SegmentTabButton(
            title = "Completados",
            count = completedCount,
            selected = selectedTab == 1,
            countHighlightColor = LavaTheme.DoneText,
            onClick = { onSelectTab(1) },
            modifier = Modifier.weight(1f)
        )
    }
}

@Composable
private fun SegmentTabButton(
    title: String,
    count: Int,
    selected: Boolean,
    countHighlightColor: Color,
    onClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    Box(
        modifier = modifier
            .clip(RoundedCornerShape(50))
            .background(if (selected) LavaTheme.CardWhite else Color.Transparent)
            .clickable(onClick = onClick)
            .padding(vertical = 10.dp),
        contentAlignment = Alignment.Center
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(5.dp)
        ) {
            Text(
                text = title,
                fontSize = 14.sp,
                fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                color = if (selected) LavaTheme.TextPrimary else LavaTheme.TextSecondary
            )
            Text(
                text = "$count",
                fontSize = 13.sp,
                fontWeight = FontWeight.Bold,
                color = if (selected) countHighlightColor else LavaTheme.TextSecondary
            )
        }
    }
}

@Composable
fun WashItemCard(
    item: WashWithPhotos,
    onClick: () -> Unit
) {
    val isCompleted = item.wash.status == "COMPLETED"
    val previewFile = if (isCompleted) {
        item.afterPhotos.lastOrNull()?.localPath ?: item.beforePhotos.firstOrNull()?.localPath
    } else {
        item.beforePhotos.firstOrNull()?.localPath
    }
    val timeText = LavaTheme.formatTime24h(
        if (isCompleted) item.wash.completedAtIso ?: item.wash.createdAtIso
        else item.wash.createdAtIso
    )

    Card(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick),
        shape = RoundedCornerShape(18.dp),
        colors = CardDefaults.cardColors(containerColor = LavaTheme.CardWhite),
        border = BorderStroke(1.dp, LavaTheme.BorderWarm)
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(12.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            // Miniatura cuadrada del camión
            Box(
                modifier = Modifier
                    .size(64.dp)
                    .clip(RoundedCornerShape(12.dp))
                    .background(LavaTheme.PeachSoft)
                    .border(1.dp, LavaTheme.BorderWarm, RoundedCornerShape(12.dp))
            ) {
                if (previewFile != null) {
                    AsyncImage(
                        model = File(previewFile),
                        contentDescription = "Foto ${item.wash.truckNumber}",
                        contentScale = ContentScale.Crop,
                        modifier = Modifier.matchParentSize()
                    )
                }
            }

            Spacer(Modifier.width(12.dp))

            Column(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        text = item.wash.truckNumber,
                        fontSize = 17.sp,
                        fontWeight = FontWeight.Bold,
                        fontFamily = FontFamily.Monospace,
                        color = LavaTheme.TextPrimary
                    )

                    StatusPill(isCompleted = isCompleted)
                }

                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    if (item.wash.interiorWash) {
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(50))
                                .background(LavaTheme.InteriorBg)
                                .padding(horizontal = 10.dp, vertical = 3.dp)
                        ) {
                            Text(
                                text = "Lavado interior",
                                fontSize = 12.sp,
                                fontWeight = FontWeight.SemiBold,
                                color = LavaTheme.InteriorText
                            )
                        }
                    } else {
                        Text(
                            text = "Solo exterior",
                            fontSize = 13.sp,
                            color = LavaTheme.TextSecondary
                        )
                    }

                    Text(
                        text = timeText,
                        fontSize = 13.sp,
                        fontFamily = FontFamily.Monospace,
                        color = LavaTheme.TextSecondary
                    )
                }
            }

            Spacer(Modifier.width(6.dp))

            Icon(
                imageVector = Icons.Default.ChevronRight,
                contentDescription = "Ver detalle",
                tint = LavaTheme.TextSecondary
            )
        }
    }
}

@Composable
fun StatusPill(isCompleted: Boolean) {
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(50))
            .background(if (isCompleted) LavaTheme.DoneBg else LavaTheme.PendingBg)
            .padding(horizontal = 10.dp, vertical = 4.dp)
    ) {
        Text(
            text = if (isCompleted) "Completado" else "Pendiente",
            fontSize = 12.sp,
            fontWeight = FontWeight.Bold,
            color = if (isCompleted) LavaTheme.DoneText else LavaTheme.PendingText
        )
    }
}