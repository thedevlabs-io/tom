import SwiftUI
import TomCore

/// A language with its download.
struct LanguageRow: View {
    @ObservedObject var model: LanguagesModel
    let language: Language

    var body: some View {
        SettingRow(title: language.name, detail: language.summary, problem: problem) { control }
    }

    private var state: LanguagesModel.State { model.states[language] ?? .missing }

    private var problem: String? {
        if case .failed(let message) = state { message } else { nil }
    }

    @ViewBuilder private var control: some View {
        switch state {
        case .missing, .failed:
            Button("Download \(size)") { model.download(language) }.buttonStyle(FilledButton())
        case .downloading(let progress):
            HStack(spacing: 10) {
                Bar(progress: progress)
                Text(progress.formatted(.percent.precision(.fractionLength(0)))).font(Theme.mono(12)).foregroundStyle(Theme.muted)
                    .frame(width: 38, alignment: .trailing)
                IconButton(name: "Cancel", icon: "xmark") { model.cancel(language) }
            }
        case .checking:
            Text("Checking…").font(Theme.mono(12)).foregroundStyle(Theme.muted)
        case .ready:
            HStack(spacing: 6) {
                Label("Ready", systemImage: "checkmark").font(Theme.sans(13, .medium)).foregroundStyle(Theme.muted)
                IconButton(name: "Remove \(language.name) from this Mac", icon: "trash") { model.remove(language) }
            }
        }
    }

    private var size: String { SpeechModel.of(language).downloadSize.formatted(.byteCount(style: .file)) }

    private struct Bar: View {
        let progress: Double
        @Environment(\.accent) private var accent

        var body: some View {
            RoundedRectangle(cornerRadius: 2).fill(Theme.raised).frame(width: 130, height: 6)
                .overlay(alignment: .leading) { RoundedRectangle(cornerRadius: 2).fill(accent.fill).frame(width: max(6, 130 * progress)) }
                .animation(.easeOut(duration: 0.2), value: progress)
        }
    }
}
