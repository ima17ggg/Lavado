package com.lavado.trabajador.ui.tabs

import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageCapture
import androidx.camera.core.ImageCaptureException
import androidx.camera.view.CameraController
import androidx.camera.view.LifecycleCameraController
import androidx.camera.view.PreviewView
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.FlashOff
import androidx.compose.material.icons.filled.FlashOn
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.outlined.Cameraswitch
import androidx.compose.material.icons.outlined.LocalShipping
import androidx.compose.material.icons.outlined.PhotoCamera
import androidx.compose.material.icons.outlined.PhotoLibrary
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.LocalLifecycleOwner
import coil3.compose.AsyncImage
import com.lavado.trabajador.ui.LavaTheme
import com.lavado.trabajador.util.PhotoStorage
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File

@Composable
fun CameraCaptureScreen(
    isBeforeStage: Boolean,
    onPhotoCaptured: (String, File) -> Unit,
    onClose: () -> Unit
) {
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    val scope = rememberCoroutineScope()

    var flashEnabled by remember { mutableStateOf(false) }
    var useBackCamera by remember { mutableStateOf(true) }
    var isProcessing by remember { mutableStateOf(false) }

    val cameraController = remember {
        LifecycleCameraController(context).apply {
            setEnabledUseCases(CameraController.IMAGE_CAPTURE)
        }
    }

    DisposableEffect(lifecycleOwner) {
        cameraController.bindToLifecycle(lifecycleOwner)
        onDispose { cameraController.unbind() }
    }

    LaunchedEffect(flashEnabled) {
        cameraController.imageCaptureFlashMode =
            if (flashEnabled) ImageCapture.FLASH_MODE_ON else ImageCapture.FLASH_MODE_OFF
    }

    LaunchedEffect(useBackCamera) {
        cameraController.cameraSelector =
            if (useBackCamera) CameraSelector.DEFAULT_BACK_CAMERA
            else CameraSelector.DEFAULT_FRONT_CAMERA
    }

    // Selector opcional desde la galería del teléfono
    val galleryPicker = rememberLauncherForActivityResult(
        ActivityResultContracts.GetContent()
    ) { uri: Uri? ->
        if (uri != null && !isProcessing) {
            isProcessing = true
            scope.launch(Dispatchers.IO) {
                val target = PhotoStorage.prepareCameraPhoto(context)
                val copied = context.contentResolver.openInputStream(uri)?.use { input ->
                    target.file.outputStream().use { output -> input.copyTo(output) }
                    true
                } ?: false

                val ok = copied && PhotoStorage.optimizeCapturedFile(target.file)
                withContext(Dispatchers.Main) {
                    isProcessing = false
                    if (ok) onPhotoCaptured(target.id, target.file)
                }
            }
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(LavaTheme.CameraDarkBg)
            .statusBarsPadding()
            .padding(horizontal = 18.dp, vertical = 14.dp),
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        // Barra superior: Cerrar | Etiqueta de etapa | Flash
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Box(
                modifier = Modifier
                    .size(42.dp)
                    .clip(CircleShape)
                    .background(Color.Black.copy(alpha = 0.4f))
                    .clickable(onClick = onClose),
                contentAlignment = Alignment.Center
            ) {
                Icon(Icons.Default.Close, contentDescription = "Cerrar", tint = Color.White)
            }

            Box(
                modifier = Modifier
                    .clip(RoundedCornerShape(50))
                    .background(Color.Black.copy(alpha = 0.45f))
                    .padding(horizontal = 16.dp, vertical = 7.dp)
            ) {
                Text(
                    text = if (isBeforeStage) "Foto de entrada · Antes" else "Foto final · Después",
                    color = Color.White,
                    fontSize = 13.sp,
                    fontWeight = FontWeight.SemiBold
                )
            }

            Box(
                modifier = Modifier
                    .size(42.dp)
                    .clip(CircleShape)
                    .background(Color.Black.copy(alpha = 0.4f))
                    .clickable { flashEnabled = !flashEnabled },
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    imageVector = if (flashEnabled) Icons.Default.FlashOn else Icons.Default.FlashOff,
                    contentDescription = "Flash",
                    tint = Color.White
                )
            }
        }

        Spacer(Modifier.height(24.dp))

        // Visor redondeado con las 4 esquinas blancas de encuadre
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
                .clip(RoundedCornerShape(24.dp))
                .background(Color.Black)
        ) {
            AndroidView(
                factory = { ctx ->
                    PreviewView(ctx).apply {
                        scaleType = PreviewView.ScaleType.FILL_CENTER
                        implementationMode = PreviewView.ImplementationMode.COMPATIBLE
                        controller = cameraController
                    }
                },
                modifier = Modifier.fillMaxSize()
            )

            // Esquinas blancas de guía visual
            Canvas(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(20.dp)
            ) {
                val len = 26.dp.toPx()
                val stroke = 2.5.dp.toPx()
                val w = size.width
                val h = size.height

                // Arriba-izquierda
                drawLine(Color.White, Offset(0f, 0f), Offset(len, 0f), stroke, StrokeCap.Round)
                drawLine(Color.White, Offset(0f, 0f), Offset(0f, len), stroke, StrokeCap.Round)
                // Arriba-derecha
                drawLine(Color.White, Offset(w - len, 0f), Offset(w, 0f), stroke, StrokeCap.Round)
                drawLine(Color.White, Offset(w, 0f), Offset(w, len), stroke, StrokeCap.Round)
                // Abajo-izquierda
                drawLine(Color.White, Offset(0f, h - len), Offset(0f, h), stroke, StrokeCap.Round)
                drawLine(Color.White, Offset(0f, h), Offset(len, h), stroke, StrokeCap.Round)
                // Abajo-derecha
                drawLine(Color.White, Offset(w - len, h), Offset(w, h), stroke, StrokeCap.Round)
                drawLine(Color.White, Offset(w, h - len), Offset(w, h), stroke, StrokeCap.Round)
            }

            if (isProcessing) {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .background(Color.Black.copy(alpha = 0.45f)),
                    contentAlignment = Alignment.Center
                ) {
                    CircularProgressIndicator(color = Color.White)
                }
            }
        }

        Spacer(Modifier.height(14.dp))

        Text(
            text = if (isBeforeStage) {
                "Encuadra el camión antes de iniciar el lavado"
            } else {
                "Encuadra el camión limpio para confirmar el resultado"
            },
            color = Color.White.copy(alpha = 0.8f),
            fontSize = 13.sp,
            textAlign = TextAlign.Center
        )

        Spacer(Modifier.height(26.dp))

        // Controles inferiores: Galería | Obturador | Cambiar cámara
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 12.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Box(
                modifier = Modifier
                    .size(48.dp)
                    .clip(RoundedCornerShape(14.dp))
                    .border(1.dp, Color.White.copy(alpha = 0.25f), RoundedCornerShape(14.dp))
                    .clickable(enabled = !isProcessing) { galleryPicker.launch("image/*") },
                contentAlignment = Alignment.Center
            ) {
                Icon(Icons.Outlined.PhotoLibrary, contentDescription = "Galería", tint = Color.White)
            }

            // Botón obturador de doble anillo
            Box(
                modifier = Modifier
                    .size(78.dp)
                    .clip(CircleShape)
                    .border(3.dp, Color.White, CircleShape)
                    .padding(6.dp)
                    .clip(CircleShape)
                    .background(LavaTheme.PeachSoft)
                    .clickable(enabled = !isProcessing) {
                        isProcessing = true
                        val target = PhotoStorage.prepareCameraPhoto(context)
                        val output = ImageCapture.OutputFileOptions.Builder(target.file).build()
                        cameraController.takePicture(
                            output,
                            ContextCompat.getMainExecutor(context),
                            object : ImageCapture.OnImageSavedCallback {
                                override fun onImageSaved(results: ImageCapture.OutputFileResults) {
                                    scope.launch(Dispatchers.IO) {
                                        PhotoStorage.optimizeCapturedFile(target.file)
                                        withContext(Dispatchers.Main) {
                                            isProcessing = false
                                            onPhotoCaptured(target.id, target.file)
                                        }
                                    }
                                }

                                override fun onError(exc: ImageCaptureException) {
                                    isProcessing = false
                                }
                            }
                        )
                    },
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    imageVector = Icons.Outlined.PhotoCamera,
                    contentDescription = "Tomar foto",
                    tint = LavaTheme.TextPrimary,
                    modifier = Modifier.size(26.dp)
                )
            }

            Box(
                modifier = Modifier
                    .size(48.dp)
                    .clip(CircleShape)
                    .background(Color.Black.copy(alpha = 0.45f))
                    .clickable(enabled = !isProcessing) { useBackCamera = !useBackCamera },
                contentAlignment = Alignment.Center
            ) {
                Icon(Icons.Outlined.Cameraswitch, contentDescription = "Girar cámara", tint = Color.White)
            }
        }
    }
}

@Composable
fun RegisterTruckScreen(
    photoFile: File,
    onRetake: () -> Unit,
    onSaveTruck: (truckNumber: String, interiorWash: Boolean) -> Unit,
    onBack: () -> Unit
) {
    var truckNumber by remember { mutableStateOf("") }
    var interiorWash by remember { mutableStateOf(false) }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(LavaTheme.BgCream)
            .statusBarsPadding()
            .padding(horizontal = 18.dp, vertical = 12.dp)
    ) {
        // Barra superior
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
                text = "Registrar camión",
                fontSize = 22.sp,
                fontWeight = FontWeight.Bold,
                color = LavaTheme.TextPrimary
            )
        }

        Column(
            modifier = Modifier
                .weight(1f)
                .verticalScroll(rememberScrollState())
                .padding(top = 18.dp),
            verticalArrangement = Arrangement.spacedBy(18.dp)
        ) {
            // Vista previa de la foto del Antes + botón Retomar
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(250.dp)
                    .clip(RoundedCornerShape(20.dp))
                    .background(LavaTheme.PeachSoft)
            ) {
                AsyncImage(
                    model = photoFile,
                    contentDescription = "Foto antes",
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
                        text = "Foto antes",
                        color = Color.White,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.SemiBold
                    )
                }

                Surface(
                    onClick = onRetake,
                    shape = RoundedCornerShape(50),
                    color = LavaTheme.CardWhite,
                    shadowElevation = 3.dp,
                    modifier = Modifier
                        .align(Alignment.BottomEnd)
                        .padding(12.dp)
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 14.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        Icon(
                            imageVector = Icons.Default.Refresh,
                            contentDescription = null,
                            tint = LavaTheme.TextPrimary,
                            modifier = Modifier.size(16.dp)
                        )
                        Text(
                            text = "Retomar",
                            fontSize = 13.sp,
                            fontWeight = FontWeight.SemiBold,
                            color = LavaTheme.TextPrimary
                        )
                    }
                }
            }

            // Campo Número de camión
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(
                    text = "Número de camión",
                    fontSize = 14.sp,
                    fontWeight = FontWeight.Bold,
                    color = LavaTheme.TextPrimary
                )

                OutlinedTextField(
                    value = truckNumber,
                    onValueChange = { truckNumber = it.uppercase() },
                    placeholder = {
                        Text(
                            text = "Ej. TR-094",
                            fontFamily = FontFamily.Monospace,
                            color = LavaTheme.TextSecondary.copy(alpha = 0.7f)
                        )
                    },
                    leadingIcon = {
                        Icon(
                            imageVector = Icons.Outlined.LocalShipping,
                            contentDescription = null,
                            tint = LavaTheme.TextPrimary
                        )
                    },
                    singleLine = true,
                    shape = RoundedCornerShape(14.dp),
                    colors = OutlinedTextFieldDefaults.colors(
                        focusedContainerColor = LavaTheme.CardWhite,
                        unfocusedContainerColor = LavaTheme.CardWhite,
                        focusedBorderColor = LavaTheme.Terracotta,
                        unfocusedBorderColor = LavaTheme.BorderWarm
                    ),
                    modifier = Modifier.fillMaxWidth()
                )

                Text(
                    text = "Aparecerá en la lista de pendientes al agregarlo.",
                    fontSize = 12.5.sp,
                    color = LavaTheme.TextSecondary
                )
            }

            // Tarjeta Lleva lavado interior
            Card(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable { interiorWash = !interiorWash },
                shape = RoundedCornerShape(16.dp),
                colors = CardDefaults.cardColors(containerColor = LavaTheme.CardWhite),
                border = BorderStroke(1.dp, LavaTheme.BorderWarm)
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 12.dp, vertical = 14.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Checkbox(
                        checked = interiorWash,
                        onCheckedChange = { interiorWash = it },
                        colors = CheckboxDefaults.colors(checkedColor = LavaTheme.Terracotta)
                    )

                    Column {
                        Text(
                            text = "Lleva lavado interior",
                            fontSize = 15.sp,
                            fontWeight = FontWeight.Bold,
                            color = LavaTheme.TextPrimary
                        )
                        Text(
                            text = "Incluye limpieza de cabina y caja",
                            fontSize = 13.sp,
                            color = LavaTheme.TextSecondary
                        )
                    }
                }
            }
        }

        Button(
            onClick = { onSaveTruck(truckNumber, interiorWash) },
            enabled = truckNumber.isNotBlank(),
            shape = RoundedCornerShape(50),
            colors = ButtonDefaults.buttonColors(containerColor = LavaTheme.Terracotta),
            modifier = Modifier
                .fillMaxWidth()
                .height(54.dp)
        ) {
            Text(
                text = "Agregar camión",
                fontSize = 16.sp,
                fontWeight = FontWeight.Bold,
                color = Color.White
            )
        }
    }
}