import SwiftUI
import TomCore

/// A model with its download, and whether Tom uses it.
struct ModelRow: View {
    @ObservedObject var models: ModelsModel
    let model: SpeechModel
    let title: String
    let detail: String
    var suggestion: String?
    /// Whether the user can choose between several models here.
    var isChoice = false

    var body: some View {
        SettingRow(title: title, tag: suggestion, detail: detail, problem: problem) { control }
    }

    private var state: ModelsModel.State { models.states[model.id] ?? .missing }

    private var problem: String? {
        if case .failed(let message) = state { message } else { nil }
    }

    @ViewBuilder private var control: some View {
        switch state {
        case .missing:
            Button("Download \(size)") { models.download(model) }.buttonStyle(QuietButton())
        case .paused(let progress):
            HStack(spacing: 6) {
                Button("Continue at \(progress.formatted(.percent.precision(.fractionLength(0))))") { models.download(model) }.buttonStyle(QuietButton())
                IconButton(name: "Delete the download", icon: "xmark") { models.cancel(model) }
            }
        case .failed:
            Button("Try Again") { models.download(model) }.buttonStyle(QuietButton())
        case .downloading(let progress):
            HStack(spacing: 10) {
                Bar(progress: progress)
                Text(progress.formatted(.percent.precision(.fractionLength(0)))).font(Theme.mono(12)).foregroundStyle(Theme.muted)
                    .frame(width: 38, alignment: .trailing)
                IconButton(name: "Cancel", icon: "xmark") { models.cancel(model) }
            }
        case .checking:
            Text("Checking…").font(Theme.mono(12)).foregroundStyle(Theme.muted)
        case .preparing:
            Text("Preparing…").font(Theme.mono(12)).foregroundStyle(Theme.muted)
        case .ready:
            HStack(spacing: 6) {
                if !isChoice || models.isInUse(model) {
                    Label(isChoice ? "In use" : "Ready", systemImage: "checkmark").font(Theme.sans(13, .medium)).foregroundStyle(Theme.text)
                } else {
                    Button("Use") { models.use(model) }.buttonStyle(QuietButton())
                }
                IconButton(name: "Remove \(model.name) from this Mac", icon: "trash") { models.remove(model) }
            }
        }
    }

    /// Rounded, such as 477 MB or 1.4 GB.
    private var size: String {
        let megabytes = Double(model.downloadSize) / 1_000_000
        return megabytes < 1000
            ? "\(megabytes.formatted(.number.precision(.fractionLength(0)))) MB"
            : "\((megabytes / 1000).formatted(.number.precision(.fractionLength(1)))) GB"
    }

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

extension Language {
    var summary: String {
        switch self {
        case .english: "For everything you say in English."
        case .tanglish: "Tamil mixed with English, written in English letters."
        }
    }
}
