package io.github.trmquang93.rustcanvas.bench.nativeapp

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.animateIntAsState
import androidx.compose.animation.core.animateOffsetAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.scale
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min

// ---- rules: a straight port of examples/game2048/src/game.rs (same xorshift seed 42) ----

enum class Dir { Up, Down, Left, Right }

class SlideMove(val from: Int, val to: Int, val merged: Boolean)

class Board2048(seed: Long) {
    val cells = IntArray(16)
    var score = 0
    private var rng: Long = seed or 1L

    init { spawn(); spawn() }

    private fun nextRand(): Long {
        rng = rng xor (rng ushr 12)
        rng = rng xor (rng shl 25)
        rng = rng xor (rng ushr 27)
        return rng * 0x2545F4914F6CDD1DL
    }

    fun spawn(): Int? {
        val empty = (0 until 16).filter { cells[it] == 0 }
        if (empty.isEmpty()) return null
        val r = nextRand()
        val cell = empty[java.lang.Long.remainderUnsigned(r, empty.size.toLong()).toInt()]
        cells[cell] = if (java.lang.Long.remainderUnsigned(r ushr 32, 10L) == 0L) 4 else 2
        return cell
    }

    private fun cell(dir: Dir, line: Int, pos: Int) = when (dir) {
        Dir.Left -> line * 4 + pos
        Dir.Right -> line * 4 + (3 - pos)
        Dir.Up -> pos * 4 + line
        Dir.Down -> (3 - pos) * 4 + line
    }

    class Result(val moved: Boolean, val moves: List<SlideMove>, val spawned: Int?)

    fun slide(dir: Dir): Result {
        var moved = false
        val moves = ArrayList<SlideMove>()
        for (i in 0 until 4) {
            val line = IntArray(4) { cells[cell(dir, i, it)] }
            val out = IntArray(4)
            var n = 0
            var lastMerged = false
            for ((from, v) in line.withIndex()) {
                if (v == 0) continue
                if (n > 0 && out[n - 1] == v && !lastMerged) {
                    out[n - 1] *= 2
                    score += out[n - 1]
                    lastMerged = true
                    moves.add(SlideMove(cell(dir, i, from), cell(dir, i, n - 1), true))
                } else {
                    out[n] = v
                    moves.add(SlideMove(cell(dir, i, from), cell(dir, i, n), false))
                    n++
                    lastMerged = false
                }
            }
            if (!out.contentEquals(line)) moved = true
            for (j in 0 until 4) cells[cell(dir, i, j)] = out[j]
        }
        return Result(moved, moves, if (moved) spawn() else null)
    }
}

// ---- state with animation, the way a Compose developer would write it ----

class Tile(val id: Int, value: Int, cell: Int, scale: Float = 1f) {
    var value by mutableStateOf(value)
    var cell by mutableStateOf(cell)
    var scale by mutableStateOf(scale)
}

class Popup(val id: Int, val text: String)

class GameState {
    var board = Board2048(42)
    val tiles = mutableStateListOf<Tile>()
    val popups = mutableStateListOf<Popup>()
    var score by mutableStateOf(0)
    var best by mutableStateOf(0)
    private var nextId = 1

    init { reset(board) }

    private fun reset(b: Board2048) {
        board = b
        tiles.clear()
        for ((i, v) in b.cells.withIndex()) if (v != 0) tiles.add(Tile(nextId++, v, i))
        score = b.score
    }

    fun newGame() = reset(Board2048(System.currentTimeMillis()))

    suspend fun swipe(dir: Dir) {
        val before = board.score
        val r = board.slide(dir)
        if (!r.moved) return
        val idAt = tiles.associate { it.cell to it }
        val survivor = HashMap<Int, Tile>()
        for (m in r.moves) if (!m.merged) idAt[m.from]?.let { survivor[m.to] = it }
        val consumed = r.moves.filter { it.merged }.mapNotNull { idAt[it.from] }
        for (m in r.moves) idAt[m.from]?.cell = m.to
        val gain = board.score - before
        if (gain > 0) {
            popups.add(Popup(nextId++, "+$gain"))
            score = board.score
            best = max(best, board.score)
        }
        delay(110)
        tiles.removeAll(consumed.toSet())
        val merged = r.moves.filter { it.merged }.map { it.to }.toSet()
        for (c in merged) survivor[c]?.let { it.value *= 2; it.scale = 1.18f }
        val spawned = r.spawned?.let { s -> Tile(nextId++, board.cells[s], s, 0f).also { tiles.add(it) } }
        delay(16)
        spawned?.scale = 1f
        delay(80)
        for (c in merged) survivor[c]?.scale = 1f
        if (gain > 0) { delay(800); popups.removeAll { true } }
    }
}

// ---- layout and view (same constants as the rustcanvas example) ----

private val GAPS = listOf(6f, 16f, 24f)

private fun tileColor(v: Int) = Color(when (v) {
    2 -> 0xFFEEE4DA; 4 -> 0xFFEDE0C8; 8 -> 0xFFF2B179; 16 -> 0xFFF59563; 32 -> 0xFFF67C5F; 64 -> 0xFFF65E3B
    128 -> 0xFFEDCF72; 256 -> 0xFFEDCC61; 512 -> 0xFFEDC850; 1024 -> 0xFFEDC53F; 2048 -> 0xFFEDC22E
    else -> 0xFF3C3A32
})

private class Rc(val x: Float, val y: Float, val w: Float, val h: Float) {
    val right get() = x + w
    val bottom get() = y + h
}

private class Lay(val title: Rc, val score: Rc, val best: Rc, val subtitle: Rc, val board: Rc, val button: Rc)

private fun layout(w: Float, h: Float): Lay {
    val fixed = 60f + 20f + 52f + GAPS.sum()
    val side = min(min(w, 420f), max(h - fixed, 0f))
    val y = max(h - (fixed + side), 0f) / 2
    val cx = w / 2
    val colW = max(side, min(w, 300f))
    val colX = cx - colW / 2
    val board = Rc(cx - side / 2, y + 60 + GAPS[0] + 20 + GAPS[1], side, side)
    val statW = min(84f, max((colW - 128) / 2, 0f))
    val best = Rc(colX + colW - statW, y, statW, 60f)
    val score = Rc(best.x - 8 - statW, y, statW, 60f)
    val bw = min(200f, w)
    return Lay(Rc(colX, y, max(score.x - 8 - colX, 0f), 60f), score, best, Rc(colX, y + 60 + GAPS[0], colW, 20f), board, Rc(cx - bw / 2, board.bottom + GAPS[2], bw, 52f))
}

private fun tileRect(b: Rc, i: Int): Rc {
    val ix = b.x + 8; val iy = b.y + 8; val iw = b.w - 16
    val t = max((iw - 24) / 4, 0f)
    return Rc(ix + (i % 4) * (t + 8), iy + (i / 4) * (t + 8), t, t)
}

private fun Modifier.at(r: Rc) = offset(r.x.dp, r.y.dp).size(r.w.dp, r.h.dp)

private fun fontFactor(v: Int) = when (v.toString().length) { 1, 2 -> 0.45f; 3 -> 0.36f; 4 -> 0.30f; else -> 0.24f }

@Composable
fun GameScreen() {
    val g = remember { GameState() }
    val scope = rememberCoroutineScope()
    BoxWithConstraints(
        Modifier.fillMaxSize().pointerInput(Unit) {
            var total = Offset.Zero
            detectDragGestures(onDragStart = { total = Offset.Zero }, onDragEnd = {
                val dir = if (abs(total.x) > abs(total.y)) (if (total.x > 0) Dir.Right else Dir.Left) else (if (total.y > 0) Dir.Down else Dir.Up)
                if (abs(total.x) >= 20 || abs(total.y) >= 20) scope.launch { g.swipe(dir) }
            }) { change, drag -> change.consume(); total += drag }
        }
    ) {
        val l = layout(maxWidth.value, maxHeight.value)
        Text("2048", Modifier.at(l.title), color = Palette.text, fontSize = 48.sp, fontWeight = FontWeight.Bold)
        StatCard(l.score, "SCORE", g.score)
        StatCard(l.best, "BEST", max(g.best, g.score))
        Text("Join the tiles, reach 2048!", Modifier.at(l.subtitle), color = Palette.muted, fontSize = 15.sp)
        for (p in g.popups) key(p.id) { PopupText(p, l.score) }
        Box(Modifier.at(l.board).shadow(6.dp, RoundedCornerShape(14.dp)).background(Color(0xFFBBADA0), RoundedCornerShape(14.dp)))
        for (i in 0 until 16) Box(Modifier.at(tileRect(l.board, i)).background(Color(0xFFCDC1B4), RoundedCornerShape(8.dp)))
        for (t in g.tiles) key(t.id) {
            val r = tileRect(l.board, t.cell)
            val pos by animateOffsetAsState(Offset(r.x, r.y), tween(110, easing = FastOutSlowInEasing), label = "slide")
            val sc by animateFloatAsState(t.scale, tween(80), label = "scale")
            val size = r.w
            Box(
                Modifier.offset(pos.x.dp, pos.y.dp).size(size.dp).scale(sc).background(tileColor(t.value), RoundedCornerShape(8.dp)),
                contentAlignment = Alignment.Center,
            ) {
                Text("${t.value}", color = if (t.value <= 4) Color(0xFF776E65) else Color.White, fontSize = (size * fontFactor(t.value)).sp, fontWeight = FontWeight.Bold)
            }
        }
        Box(
            Modifier.at(l.button).clip(RoundedCornerShape(14.dp)).background(Palette.accent).clickable { g.newGame() },
            contentAlignment = Alignment.Center,
        ) { Text("New game", color = Color.White, fontSize = 17.sp, fontWeight = FontWeight.Bold) }
    }
}

@Composable
private fun StatCard(r: Rc, label: String, value: Int) {
    val shown by animateIntAsState(value, tween(300), label = "score")
    Box(Modifier.at(r).background(Color(0xFFBBADA0), RoundedCornerShape(10.dp)), contentAlignment = Alignment.Center) {
        androidx.compose.foundation.layout.Column(horizontalAlignment = Alignment.CenterHorizontally) {
            Text(label, color = Color(0xFFEEE4DA), fontSize = 11.sp, fontWeight = FontWeight.Bold)
            Text("$shown", color = Color.White, fontSize = if ("$shown".length > 5) 18.sp else 22.sp, fontWeight = FontWeight.Bold, textAlign = TextAlign.Center)
        }
    }
}

@Composable
private fun PopupText(p: Popup, card: Rc) {
    val k = remember { Animatable(0f) }
    LaunchedEffect(Unit) { k.animateTo(1f, tween(900)) }
    Text(
        p.text,
        Modifier.offset(card.x.dp, (card.y - 6 - 22 - 30 * k.value).dp).size(card.w.dp, 22.dp).alpha(1f - k.value),
        color = Palette.accent, fontSize = 18.sp, fontWeight = FontWeight.Bold, textAlign = TextAlign.Center,
    )
}
