package __BUNDLE_ID__

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import uniffi.__CRATE__.Counter
import uniffi.__CRATE__.greeting

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Debug aid for automated checks: `am start ... --ei autoplay N` presses "+" N times.
        setContent { CounterScreen(intent.getIntExtra("autoplay", 0)) }
    }
}

/** UI only. All logic lives in Rust (`Counter`, `greeting` from the generated bindings). */
@Composable
fun CounterScreen(autoplay: Int) {
    val counter = remember { Counter(0L) }
    var value by remember { mutableStateOf(0L) }

    LaunchedEffect(Unit) {
        repeat(autoplay) { counter.increment() }
        value = counter.value()
    }

    Column(
        Modifier.fillMaxSize().padding(16.dp),
        verticalArrangement = Arrangement.Center,
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(greeting("__APP_NAME__"), fontSize = 20.sp)
        Spacer(Modifier.height(24.dp))
        Text("$value", fontSize = 72.sp, fontWeight = FontWeight.Bold)
        Spacer(Modifier.height(24.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            Button(onClick = { counter.decrement(); value = counter.value() }) { Text("−", fontSize = 24.sp) }
            Button(onClick = { counter.increment(); value = counter.value() }) { Text("+", fontSize = 24.sp) }
        }
        Spacer(Modifier.height(16.dp))
        Button(onClick = { counter.reset(); value = counter.value() }) { Text("Reset") }
    }
}
