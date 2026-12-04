package io.github.trmquang93.rustcanvas.bench.nativeapp

import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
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
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.scale
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

enum class Filter(val label: String) { All("All"), Active("Active"), Done("Done") }

data class TaskItem(val id: Int, val title: String, val done: Boolean = false)

class TodoState(rows: Int) {
    val tasks = mutableStateListOf<TaskItem>().apply {
        if (rows > 0) addAll((1..rows).map { TaskItem(it, "Task %04d".format(it)) })
        else addAll(listOf("Buy milk", "Write the framework", "Ship it").mapIndexed { i, t -> TaskItem(i + 1, t) })
    }
    var filter by mutableStateOf(Filter.All)
    var draft by mutableStateOf("")
    private var nextId = tasks.size + 1

    val visible get() = tasks.filter { filter == Filter.All || (filter == Filter.Active) != it.done }
    val left get() = tasks.count { !it.done }

    fun add() {
        val title = draft.trim()
        if (title.isEmpty()) return
        tasks.add(TaskItem(nextId++, title))
        draft = ""
    }
    fun toggle(id: Int) {
        val i = tasks.indexOfFirst { it.id == id }
        if (i >= 0) tasks[i] = tasks[i].copy(done = !tasks[i].done)
    }
    fun delete(id: Int) { tasks.removeAll { it.id == id } }
    fun clearDone() { tasks.removeAll { it.done } }
}

@Composable
fun TodoScreen(rows: Int) {
    val s = remember { TodoState(rows) }
    val canAdd = s.draft.isNotBlank()
    Column(Modifier.fillMaxSize()) {
        Text("Todo", Modifier.height(40.dp), color = Palette.text, fontSize = 28.sp, fontWeight = FontWeight.Bold)
        Text("${s.left} left", Modifier.height(22.dp), color = Palette.muted, fontSize = 15.sp)
        Spacer(Modifier.height(12.dp))
        Row(Modifier.fillMaxWidth().height(48.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            BasicTextField(
                value = s.draft,
                onValueChange = { s.draft = it },
                singleLine = true,
                textStyle = TextStyle(color = Palette.text, fontSize = 17.sp),
                cursorBrush = SolidColor(Palette.accent),
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                keyboardActions = KeyboardActions(onDone = { s.add() }),
                modifier = Modifier.weight(1f).height(48.dp).clip(RoundedCornerShape(12.dp)).background(Palette.card),
                decorationBox = { inner ->
                    Box(Modifier.padding(horizontal = 14.dp), contentAlignment = Alignment.CenterStart) {
                        if (s.draft.isEmpty()) Text("What needs doing?", color = Palette.muted, fontSize = 17.sp)
                        inner()
                    }
                },
            )
            Box(
                Modifier.width(80.dp).height(48.dp).clip(RoundedCornerShape(14.dp))
                    .background(if (canAdd) Palette.accent else Palette.card.copy(alpha = 0.6f))
                    .clickable(enabled = canAdd) { s.add() },
                contentAlignment = Alignment.Center,
            ) {
                Text("Add", color = if (canAdd) Color.White else Palette.muted.copy(alpha = 0.7f), fontSize = 17.sp, fontWeight = FontWeight.Bold)
            }
        }
        Spacer(Modifier.height(12.dp))
        Row(Modifier.fillMaxWidth().height(40.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for (f in Filter.entries) {
                val on = s.filter == f
                Box(
                    Modifier.weight(1f).fillMaxSize().clip(RoundedCornerShape(14.dp))
                        .background(if (on) Palette.accent else Palette.card).clickable { s.filter = f },
                    contentAlignment = Alignment.Center,
                ) { Text(f.label, color = if (on) Color.White else Palette.text, fontSize = 17.sp, fontWeight = FontWeight.Bold) }
            }
        }
        Spacer(Modifier.height(12.dp))
        val visible = s.visible
        if (visible.isEmpty()) Text("Nothing here.", color = Palette.muted, fontSize = 16.sp)
        LazyColumn(Modifier.weight(1f).fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            items(visible, key = { it.id }) { t -> TaskRow(t, { s.toggle(t.id) }, { s.delete(t.id) }) }
        }
        Box(Modifier.fillMaxWidth().height(60.dp), contentAlignment = Alignment.BottomCenter) {
            if (s.tasks.any { it.done }) {
                Box(
                    Modifier.fillMaxWidth().height(52.dp).clip(RoundedCornerShape(14.dp)).background(Palette.card).clickable { s.clearDone() },
                    contentAlignment = Alignment.Center,
                ) { Text("Clear done", color = Palette.text, fontSize = 17.sp, fontWeight = FontWeight.Bold) }
            }
        }
    }
}

@Composable
fun TaskRow(t: TaskItem, toggle: () -> Unit, delete: () -> Unit) {
    val fill by animateFloatAsState(if (t.done) 1f else 0f, tween(220, easing = FastOutSlowInEasing), label = "check")
    Row(
        Modifier.fillMaxWidth().height(56.dp).clip(RoundedCornerShape(14.dp)).background(Palette.card).clickable(onClick = toggle),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Spacer(Modifier.width(14.dp))
        Box(Modifier.size(26.dp).clip(RoundedCornerShape(8.dp)).background(Palette.muted.copy(alpha = 0.35f))) {
            Box(Modifier.fillMaxSize().scale(fill).clip(RoundedCornerShape(8.dp)).background(Palette.accent))
        }
        Spacer(Modifier.width(14.dp))
        Text(t.title, Modifier.weight(1f), color = if (t.done) Palette.text.copy(alpha = 0.45f) else Palette.text, fontSize = 17.sp)
        Box(Modifier.size(56.dp).clickable(onClick = delete), contentAlignment = Alignment.Center) {
            Text("✕", color = Palette.muted, fontSize = 16.sp)
        }
    }
}
