import SwiftUI

enum Filter: String, CaseIterable { case all = "All", active = "Active", done = "Done" }

struct TaskItem: Identifiable {
    let id: Int
    var title: String
    var done = false
}

@Observable final class TodoModel {
    var tasks: [TaskItem]
    var filter = Filter.all
    var draft = ""
    private var nextId: Int

    init(rows: Int) {
        let all: [TaskItem]
        if rows > 0 {
            all = (1...rows).map { TaskItem(id: $0, title: String(format: "Task %04d", $0)) }
        } else {
            all = ["Buy milk", "Write the framework", "Ship it"].enumerated().map { TaskItem(id: $0 + 1, title: $1) }
        }
        tasks = all
        nextId = all.count + 1
    }

    var visible: [TaskItem] {
        tasks.filter { filter == .all || (filter == .active ? !$0.done : $0.done) }
    }
    var left: Int { tasks.filter { !$0.done }.count }

    func add() {
        let title = draft.trimmingCharacters(in: .whitespaces)
        guard !title.isEmpty else { return }
        tasks.append(TaskItem(id: nextId, title: title))
        nextId += 1
        draft = ""
    }
    func toggle(_ id: Int) {
        guard let i = tasks.firstIndex(where: { $0.id == id }) else { return }
        withAnimation(.easeOut(duration: 0.22)) { tasks[i].done.toggle() }
    }
    func delete(_ id: Int) { tasks.removeAll { $0.id == id } }
    func clearDone() { tasks.removeAll { $0.done } }
}

struct TodoView: View {
    @State private var model: TodoModel
    @FocusState private var focused: Bool

    init(rows: Int) { _model = State(initialValue: TodoModel(rows: rows)) }

    var body: some View {
        let _ = TouchProbe.rendered()  // bench probe: the view was re-evaluated (inert without -touchprobe 1)
        VStack(alignment: .leading, spacing: 0) {
            Text("Todo").font(.system(size: 28, weight: .bold)).foregroundStyle(Palette.text)
                .frame(height: 40, alignment: .leading)
            Text("\(model.left) left").font(.system(size: 15)).foregroundStyle(Palette.muted)
                .frame(height: 22, alignment: .leading)
            Spacer().frame(height: 12)

            HStack(spacing: 8) {
                TextField("What needs doing?", text: $model.draft)
                    .focused($focused)
                    .font(.system(size: 17))
                    .padding(.horizontal, 14)
                    .frame(height: 48)
                    .background(RoundedRectangle(cornerRadius: 12).fill(Palette.card))
                    .submitLabel(.done)
                    .onSubmit { model.add() }
                Button("Add") { model.add() }
                    .font(.system(size: 17, weight: .bold))
                    .foregroundStyle(model.draft.trimmingCharacters(in: .whitespaces).isEmpty ? Palette.muted.opacity(0.7) : .white)
                    .frame(width: 80, height: 48)
                    .background(RoundedRectangle(cornerRadius: 14).fill(model.draft.trimmingCharacters(in: .whitespaces).isEmpty ? Palette.card.opacity(0.6) : Palette.accent))
                    .disabled(model.draft.trimmingCharacters(in: .whitespaces).isEmpty)
            }
            Spacer().frame(height: 12)

            HStack(spacing: 8) {
                ForEach(Filter.allCases, id: \.self) { f in
                    Button(f.rawValue) { model.filter = f; TouchProbe.changed() }
                        .font(.system(size: 17, weight: .bold))
                        .foregroundStyle(model.filter == f ? .white : Palette.text)
                        .frame(maxWidth: .infinity, minHeight: 40, maxHeight: 40)
                        .background(RoundedRectangle(cornerRadius: 14).fill(model.filter == f ? Palette.accent : Palette.card))
                }
            }
            Spacer().frame(height: 12)

            if model.visible.isEmpty {
                Text("Nothing here.").font(.system(size: 16)).foregroundStyle(Palette.muted)
            }
            ScrollView {
                LazyVStack(spacing: 8) {
                    ForEach(model.visible) { t in
                        TaskRow(task: t, toggle: { model.toggle(t.id) }, delete: { model.delete(t.id) })
                    }
                }
            }
            .frame(maxHeight: .infinity)

            ZStack(alignment: .bottom) {
                if model.tasks.contains(where: { $0.done }) {
                    Button("Clear done") { model.clearDone() }
                        .font(.system(size: 17, weight: .bold))
                        .foregroundStyle(Palette.text)
                        .frame(maxWidth: .infinity, minHeight: 52, maxHeight: 52)
                        .background(RoundedRectangle(cornerRadius: 14).fill(Palette.card))
                }
            }
            .frame(height: 60, alignment: .bottom)
        }
        .padding(16)
        .contentShape(Rectangle())
        .onTapGesture { focused = false }
    }
}

struct TaskRow: View {
    let task: TaskItem
    let toggle: () -> Void
    let delete: () -> Void

    var body: some View {
        HStack(spacing: 14) {
            ZStack {
                RoundedRectangle(cornerRadius: 8).fill(Palette.muted.opacity(0.35))
                RoundedRectangle(cornerRadius: 8).fill(Palette.accent).scaleEffect(task.done ? 1 : 0)
            }
            .frame(width: 26, height: 26)
            Text(task.title).font(.system(size: 17)).foregroundStyle(task.done ? Palette.text.opacity(0.45) : Palette.text)
            Spacer()
            Button(action: delete) {
                Text("✕").font(.system(size: 16)).foregroundStyle(Palette.muted).frame(width: 56, height: 56)
            }
            .buttonStyle(.plain)
        }
        .padding(.leading, 14)
        .frame(height: 56)
        .background(RoundedRectangle(cornerRadius: 14).fill(Palette.card))
        .contentShape(Rectangle())
        .onTapGesture(perform: toggle)
    }
}
