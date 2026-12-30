package com.lavado.trabajador

import android.Manifest
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.viewmodel.compose.viewModel
import com.lavado.trabajador.sync.WashSyncWorker
import com.lavado.trabajador.ui.LavaScreen
import com.lavado.trabajador.ui.LavaTheme
import com.lavado.trabajador.ui.WorkerViewModel
import com.lavado.trabajador.ui.components.KpiSummaryRow
import com.lavado.trabajador.ui.components.SegmentedWashTabs
import com.lavado.trabajador.ui.components.TopHeaderBar
import com.lavado.trabajador.ui.components.WashItemCard
import com.lavado.trabajador.ui.tabs.CameraCaptureScreen
import com.lavado.trabajador.ui.tabs.FinalReviewScreen
import com.lavado.trabajador.ui.tabs.RegisterTruckScreen
import com.lavado.trabajador.ui.tabs.WashDetailScreen

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        WashSyncWorker.enqueue(this)

        setContent {
            MaterialTheme {
                LavaFlotaApp()
            }
        }
    }
}

@Composable
fun LavaFlotaApp(vm: WorkerViewModel = viewModel()) {
    val currentScreen by vm.currentScreen.collectAsState()
    val pendingWashes by vm.pendingWashes.collectAsState()
    val completedWashes by vm.completedWashes.collectAsState()
    val pendingUploads by vm.pendingUploadsCount.collectAsState()
    val selectedTab by vm.selectedTab.collectAsState()

    val cameraPermission = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission()
    ) {}

    LaunchedEffect(Unit) {
        cameraPermission.launch(Manifest.permission.CAMERA)
    }

    BackHandler(enabled = currentScreen !is LavaScreen.Home) {
        vm.goHome()
    }

    val allToday = pendingWashes + completedWashes

    when (val screen = currentScreen) {
        is LavaScreen.Home -> {
            Scaffold(
                containerColor = LavaTheme.BgCream,
                floatingActionButton = {
                    FloatingActionButton(
                        onClick = { vm.startNewTruckCamera() },
                        shape = CircleShape,
                        containerColor = LavaTheme.Terracotta,
                        contentColor = Color.White,
                        modifier = Modifier.size(58.dp)
                    ) {
                        Icon(
                            imageVector = Icons.Default.Add,
                            contentDescription = "Nuevo camión",
                            modifier = Modifier.size(28.dp)
                        )
                    }
                }
            ) { innerPadding ->
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .padding(innerPadding)
                        .padding(horizontal = 18.dp),
                    verticalArrangement = Arrangement.spacedBy(16.dp)
                ) {
                    TopHeaderBar(
                        pendingUploadsCount = pendingUploads,
                        onSyncRequested = { vm.triggerManualSync() }
                    )

                    KpiSummaryRow(
                        pendingCount = pendingWashes.size,
                        completedCount = completedWashes.size
                    )

                    SegmentedWashTabs(
                        selectedTab = selectedTab,
                        pendingCount = pendingWashes.size,
                        completedCount = completedWashes.size,
                        onSelectTab = { vm.selectTab(it) }
                    )

                    val visibleList = if (selectedTab == 0) pendingWashes else completedWashes

                    if (visibleList.isEmpty()) {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .weight(1f),
                            contentAlignment = Alignment.Center
                        ) {
                            Text(
                                text = if (selectedTab == 0) {
                                    "No hay camiones pendientes hoy.\nToca '+' para registrar una entrada."
                                } else {
                                    "Aún no hay camiones completados hoy."
                                },
                                fontSize = 14.sp,
                                color = LavaTheme.TextSecondary,
                                textAlign = TextAlign.Center
                            )
                        }
                    } else {
                        LazyColumn(
                            modifier = Modifier.weight(1f),
                            contentPadding = PaddingValues(bottom = 88.dp),
                            verticalArrangement = Arrangement.spacedBy(12.dp)
                        ) {
                            items(visibleList, key = { it.wash.id }) { item ->
                                WashItemCard(
                                    item = item,
                                    onClick = { vm.openWashDetail(item.wash.id) }
                                )
                            }
                        }
                    }
                }
            }
        }

        is LavaScreen.Camera -> {
            CameraCaptureScreen(
                isBeforeStage = screen.targetWashId == null,
                onPhotoCaptured = { photoId, file ->
                    vm.onPhotoCaptured(photoId, file, screen.targetWashId)
                },
                onClose = {
                    if (screen.targetWashId != null) {
                        vm.openWashDetail(screen.targetWashId)
                    } else {
                        vm.goHome()
                    }
                }
            )
        }

        is LavaScreen.RegisterTruck -> {
            RegisterTruckScreen(
                photoFile = screen.photoFile,
                onRetake = { vm.retakeBeforePhoto(screen.photoFile) },
                onSaveTruck = { number, interior ->
                    vm.saveNewPendingTruck(number, interior, screen.photoId, screen.photoFile)
                },
                onBack = { vm.retakeBeforePhoto(screen.photoFile) }
            )
        }

        is LavaScreen.WashDetail -> {
            val found = allToday.firstOrNull { it.wash.id == screen.washId }
            if (found != null) {
                WashDetailScreen(
                    item = found,
                    onFinishTruck = { vm.startFinishTruckCamera(found.wash.id) },
                    onBack = { vm.goHome() }
                )
            } else {
                LaunchedEffect(Unit) { vm.goHome() }
            }
        }

        is LavaScreen.FinalReview -> {
            val found = allToday.firstOrNull { it.wash.id == screen.washId }
            if (found != null) {
                FinalReviewScreen(
                    item = found,
                    afterPhotoFile = screen.afterPhotoFile,
                    onRejectAndRetake = {
                        vm.rejectFinalReviewAndRetake(found.wash.id, screen.afterPhotoFile)
                    },
                    onConfirmComplete = {
                        vm.confirmCompleteTruck(
                            found.wash.id,
                            screen.afterPhotoId,
                            screen.afterPhotoFile
                        )
                    }
                )
            } else {
                LaunchedEffect(Unit) { vm.goHome() }
            }
        }
    }
}