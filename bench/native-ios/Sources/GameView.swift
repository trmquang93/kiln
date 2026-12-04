import SwiftUI

// MARK: rules (a straight port of examples/game2048/src/game.rs, same xorshift seed 42)

enum Dir { case up, down, left, right }

struct SlideMove { let from: Int; let to: Int; let merged: Bool }

struct Board2048 {
    var cells = [Int](repeating: 0, count: 16)
    var score = 0
    private var rng: UInt64

    init(seed: UInt64) {
        rng = seed | 1
        _ = spawn()
        _ = spawn()
    }

    private mutating func nextRand() -> UInt64 {
        rng ^= rng >> 12
        rng ^= rng << 25
        rng ^= rng >> 27
        return rng &* 0x2545_F491_4F6C_DD1D
    }

    mutating func spawn() -> Int? {
        let empty = (0..<16).filter { cells[$0] == 0 }
        if empty.isEmpty { return nil }
        let r = nextRand()
        let cell = empty[Int(r % UInt64(empty.count))]
        cells[cell] = (r >> 32) % 10 == 0 ? 4 : 2
        return cell
    }

    private func cell(_ dir: Dir, _ line: Int, _ pos: Int) -> Int {
        switch dir {
        case .left: return line * 4 + pos
        case .right: return line * 4 + (3 - pos)
        case .up: return pos * 4 + line
        case .down: return (3 - pos) * 4 + line
        }
    }

    /// Slides every line toward its edge, merging equal neighbours once. `moves` says where each tile went.
    mutating func slide(_ dir: Dir) -> (moved: Bool, moves: [SlideMove], spawned: Int?) {
        var moved = false
        var moves: [SlideMove] = []
        for i in 0..<4 {
            let line = (0..<4).map { cells[cell(dir, i, $0)] }
            var out = [Int](repeating: 0, count: 4)
            var n = 0
            var lastMerged = false
            for (from, v) in line.enumerated() where v != 0 {
                if n > 0 && out[n - 1] == v && !lastMerged {
                    out[n - 1] *= 2
                    score += out[n - 1]
                    lastMerged = true
                    moves.append(SlideMove(from: cell(dir, i, from), to: cell(dir, i, n - 1), merged: true))
                } else {
                    out[n] = v
                    moves.append(SlideMove(from: cell(dir, i, from), to: cell(dir, i, n), merged: false))
                    n += 1
                    lastMerged = false
                }
            }
            if out != line { moved = true }
            for j in 0..<4 { cells[cell(dir, i, j)] = out[j] }
        }
        let spawned = moved ? spawn() : nil
        return (moved, moves, spawned)
    }
}

// MARK: model with animation, the way a SwiftUI developer would write it

struct Tile: Identifiable {
    let id: Int
    var value: Int
    var cell: Int
    var scale: CGFloat = 1
}

struct Popup: Identifiable { let id: Int; let text: String }

@Observable final class GameModel {
    var board = Board2048(seed: 42)
    var tiles: [Tile] = []
    var score = 0
    var best = 0
    var popups: [Popup] = []
    private var nextId = 1

    init() { reset(board) }

    private func reset(_ b: Board2048) {
        board = b
        tiles = []
        for (i, v) in b.cells.enumerated() where v != 0 {
            tiles.append(Tile(id: nextId, value: v, cell: i))
            nextId += 1
        }
        score = b.score
    }

    func newGame() {
        reset(Board2048(seed: UInt64(Date().timeIntervalSince1970 * 1000)))
    }

    func swipe(_ dir: Dir) {
        let before = board.score
        let r = board.slide(dir)
        guard r.moved else { return }
        let idAt = Dictionary(uniqueKeysWithValues: tiles.map { ($0.cell, $0.id) })
        var consumed: [Int] = []
        var survivor: [Int: Int] = [:] // target cell -> id of the tile that stays
        for m in r.moves where !m.merged { survivor[m.to] = idAt[m.from] }
        withAnimation(.easeOut(duration: 0.11)) {
            for m in r.moves {
                if let id = idAt[m.from], let i = tiles.firstIndex(where: { $0.id == id }) { tiles[i].cell = m.to }
            }
        }
        for m in r.moves where m.merged { if let id = idAt[m.from] { consumed.append(id) } }
        let gain = board.score - before
        if gain > 0 {
            let pop = Popup(id: nextId, text: "+\(gain)")
            nextId += 1
            popups.append(pop)
            withAnimation(.easeOut(duration: 0.3)) { score = board.score }
            best = max(best, board.score)
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.9) { self.popups.removeAll { $0.id == pop.id } }
        }
        let mergedCells = Set(r.moves.filter { $0.merged }.map { $0.to })
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.11) {
            self.tiles.removeAll { consumed.contains($0.id) }
            for cell in mergedCells {
                if let id = survivor[cell], let i = self.tiles.firstIndex(where: { $0.id == id }) {
                    self.tiles[i].value *= 2
                    withAnimation(.easeOut(duration: 0.08)) { self.tiles[i].scale = 1.18 }
                    DispatchQueue.main.asyncAfter(deadline: .now() + 0.08) {
                        if let j = self.tiles.firstIndex(where: { $0.id == id }) { withAnimation(.easeOut(duration: 0.08)) { self.tiles[j].scale = 1 } }
                    }
                }
            }
            if let s = r.spawned {
                let id = self.nextId
                self.nextId += 1
                self.tiles.append(Tile(id: id, value: self.board.cells[s], cell: s, scale: 0))
                withAnimation(.easeOut(duration: 0.16)) {
                    if let j = self.tiles.firstIndex(where: { $0.id == id }) { self.tiles[j].scale = 1 }
                }
            }
        }
    }
}

// MARK: layout and view (same constants as the rustcanvas example)

private let gaps: [CGFloat] = [6, 16, 24]

private func tileColor(_ v: Int) -> Color {
    switch v {
    case 2: return Color(hex: 0xEEE4DA)
    case 4: return Color(hex: 0xEDE0C8)
    case 8: return Color(hex: 0xF2B179)
    case 16: return Color(hex: 0xF59563)
    case 32: return Color(hex: 0xF67C5F)
    case 64: return Color(hex: 0xF65E3B)
    case 128: return Color(hex: 0xEDCF72)
    case 256: return Color(hex: 0xEDCC61)
    case 512: return Color(hex: 0xEDC850)
    case 1024: return Color(hex: 0xEDC53F)
    case 2048: return Color(hex: 0xEDC22E)
    default: return Color(hex: 0x3C3A32)
    }
}

private struct Lay {
    var title, scoreCard, bestCard, subtitle, board, button: CGRect
}

private func layout(_ area: CGRect) -> Lay {
    let fixed: CGFloat = 60 + 20 + 52 + gaps.reduce(0, +)
    let side = min(area.width, 420, max(area.height - fixed, 0))
    let y = area.minY + max(area.height - (fixed + side), 0) / 2
    let cx = area.midX
    let colW = max(side, min(area.width, 300))
    let colX = cx - colW / 2
    let board = CGRect(x: cx - side / 2, y: y + 60 + gaps[0] + 20 + gaps[1], width: side, height: side)
    let statW = min(84, max((colW - 128) / 2, 0))
    let best = CGRect(x: colX + colW - statW, y: y, width: statW, height: 60)
    let score = CGRect(x: best.minX - 8 - statW, y: y, width: statW, height: 60)
    let bw = min(200, area.width)
    return Lay(
        title: CGRect(x: colX, y: y, width: max(score.minX - 8 - colX, 0), height: 60),
        scoreCard: score, bestCard: best,
        subtitle: CGRect(x: colX, y: y + 60 + gaps[0], width: colW, height: 20),
        board: board,
        button: CGRect(x: cx - bw / 2, y: board.maxY + gaps[2], width: bw, height: 52))
}

private func tileRect(_ board: CGRect, _ i: Int) -> CGRect {
    let inner = board.insetBy(dx: 8, dy: 8)
    let t = max((inner.width - 24) / 4, 0)
    return CGRect(x: inner.minX + CGFloat(i % 4) * (t + 8), y: inner.minY + CGFloat(i / 4) * (t + 8), width: t, height: t)
}

private extension View {
    func at(_ r: CGRect) -> some View { frame(width: r.width, height: r.height).position(x: r.midX, y: r.midY) }
}

struct GameView: View {
    @State private var model = GameModel()

    var body: some View {
        GeometryReader { geo in
            let l = layout(CGRect(x: 16, y: 16, width: max(geo.size.width - 32, 0), height: max(geo.size.height - 32, 0)))
            ZStack(alignment: .topLeading) {
                Text("2048").font(.system(size: 48, weight: .bold)).foregroundStyle(Palette.text)
                    .frame(width: l.title.width, height: l.title.height, alignment: .leading).position(x: l.title.midX, y: l.title.midY)
                statCard(l.scoreCard, "SCORE", model.score)
                statCard(l.bestCard, "BEST", max(model.best, model.score))
                Text("Join the tiles, reach 2048!").font(.system(size: 15)).foregroundStyle(Palette.muted)
                    .frame(width: l.subtitle.width, height: l.subtitle.height, alignment: .leading).position(x: l.subtitle.midX, y: l.subtitle.midY)
                ForEach(model.popups) { p in
                    PopupView(text: p.text).at(CGRect(x: l.scoreCard.minX, y: l.scoreCard.minY - 6 - 22, width: l.scoreCard.width, height: 22))
                }
                RoundedRectangle(cornerRadius: 14).fill(Color(hex: 0xBBADA0)).at(l.board)
                    .shadow(color: .black.opacity(0.10), radius: 6, y: 3)
                ForEach(0..<16, id: \.self) { i in
                    RoundedRectangle(cornerRadius: 8).fill(Color(hex: 0xCDC1B4)).at(tileRect(l.board, i))
                }
                ForEach(model.tiles) { t in
                    let r = tileRect(l.board, t.cell)
                    ZStack {
                        RoundedRectangle(cornerRadius: 8).fill(tileColor(t.value))
                        Text("\(t.value)").font(.system(size: r.width * fontFactor(t.value), weight: .bold))
                            .foregroundStyle(t.value <= 4 ? Color(hex: 0x776E65) : .white)
                    }
                    .scaleEffect(t.scale)
                    .at(r)
                }
                Button("New game") { model.newGame() }
                    .font(.system(size: 17, weight: .bold)).foregroundStyle(.white)
                    .frame(width: l.button.width, height: l.button.height)
                    .background(RoundedRectangle(cornerRadius: 14).fill(Palette.accent))
                    .position(x: l.button.midX, y: l.button.midY)
            }
            .frame(width: geo.size.width, height: geo.size.height)
            .contentShape(Rectangle())
            .gesture(DragGesture(minimumDistance: 20).onEnded { v in
                let (dx, dy) = (v.translation.width, v.translation.height)
                if abs(dx) > abs(dy) { model.swipe(dx > 0 ? .right : .left) } else { model.swipe(dy > 0 ? .down : .up) }
            })
        }
    }

    private func fontFactor(_ v: Int) -> CGFloat {
        switch String(v).count { case 0...2: return 0.45; case 3: return 0.36; case 4: return 0.30; default: return 0.24 }
    }

    private func statCard(_ r: CGRect, _ label: String, _ value: Int) -> some View {
        VStack(spacing: 1) {
            Text(label).font(.system(size: 11, weight: .bold)).foregroundStyle(Color(hex: 0xEEE4DA))
            Text("\(value)").font(.system(size: String(value).count > 5 ? 18 : 22, weight: .bold)).foregroundStyle(.white)
                .contentTransition(.numericText(value: Double(value)))
        }
        .frame(width: r.width, height: r.height)
        .background(RoundedRectangle(cornerRadius: 10).fill(Color(hex: 0xBBADA0)))
        .position(x: r.midX, y: r.midY)
    }
}

struct PopupView: View {
    let text: String
    @State private var shown = false
    var body: some View {
        Text(text).font(.system(size: 18, weight: .bold)).foregroundStyle(Palette.accent)
            .offset(y: shown ? -30 : 0).opacity(shown ? 0 : 1)
            .onAppear { withAnimation(.easeOut(duration: 0.9)) { shown = true } }
    }
}
