package io.github.trmquang93.rustcanvas.bench.nativeapp

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

/**
 * The native Jetpack Compose baseline for the rustcanvas benchmark: the same todo and 2048 screens, built
 * the way an Android developer would (LazyColumn, animate*AsState), with the same constants.
 * Intent extras: `--es screen todo|game` (default todo), `--ei rows N` (todo rows, default 3).
 */
class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val screen = intent.getStringExtra("screen") ?: "todo"
        val rows = intent.getIntExtra("rows", 0)
        setContent { Root(screen, rows) }
    }
}

object Palette {
    val bg = Color(0xFFFAF8EF)
    val card = Color(0xFFEAE4D6)
    val text = Color(0xFF3C3A32)
    val muted = Color(0xFF8A8478)
    val accent = Color(0xFFE8663A)
}

@Composable
fun Root(screen: String, rows: Int) {
    Box(
        Modifier
            .fillMaxSize()
            .background(Palette.bg)
            .windowInsetsPadding(WindowInsets.safeDrawing)
            .padding(16.dp)
    ) {
        if (screen == "game") GameScreen() else TodoScreen(rows)
    }
}
