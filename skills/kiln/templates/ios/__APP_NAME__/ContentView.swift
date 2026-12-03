import SwiftUI

/// UI only. All logic lives in Rust; `Counter` and `greeting(name:)` come from the generated
/// bindings in Generated/__CRATE__.swift.
struct ContentView: View {
    @State private var counter = Counter(start: 0)
    @State private var value: Int64 = 0

    var body: some View {
        VStack(spacing: 24) {
            Text(greeting(name: "__APP_NAME__")).font(.title3)
            Text("\(value)")
                .font(.system(size: 72, weight: .bold))
                .monospacedDigit()
            HStack(spacing: 16) {
                Button("−") { counter.decrement(); refresh() }
                Button("+") { counter.increment(); refresh() }
            }
            .buttonStyle(.borderedProminent)
            .font(.title)
            Button("Reset") { counter.reset(); refresh() }
        }
        .padding()
        .onAppear {
            refresh()
            // Debug aid for automated checks: launch with `-autoplay N` to press "+" N times.
            let args = ProcessInfo.processInfo.arguments
            if let k = args.firstIndex(of: "-autoplay"), k + 1 < args.count, let n = Int(args[k + 1]) {
                for _ in 0..<n { counter.increment() }
                refresh()
            }
        }
    }

    private func refresh() { value = counter.value() }
}
