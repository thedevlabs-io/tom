import SwiftUI
import TomCore

struct DictationsPane: View {
    @ObservedObject var model: DictationsModel
    @ObservedObject var options: OptionsModel

    var body: some View {
        Page {
            PageHeader(title: "Dictations") {
                if !model.isEmpty {
                    SearchField(prompt: "Search", text: $model.search)
                    IconButton(name: "Delete all dictations", icon: "trash") { model.isConfirmingDeleteAll = true }
                }
            }
            if let problem = model.problem { ProblemLabel(text: problem) }
            if let file = model.fileSetAside {
                HStack {
                    ProblemLabel(text: "The older dictations are damaged, so Tom set them aside.")
                    Button("Show in Finder") { NSWorkspace.shared.activateFileViewerSelecting([file]) }.buttonStyle(QuietButton())
                }
                .padding(.bottom, 12)
            }
            if model.isEmpty { firstDictation } else if model.days.isEmpty { nothingFound }
            LazyVStack(alignment: .leading, spacing: 8) {
                ForEach(model.days) { day in
                    Text(DayName.of(day.id)).font(Theme.sans(13, .medium)).foregroundStyle(Theme.muted).padding(.top, 10)
                    ForEach(day.dictations) { DictationCard(dictation: $0, delete: model.delete) }
                }
            }
        }
        .confirmationDialog("Delete all dictations?", isPresented: $model.isConfirmingDeleteAll) {
            Button("Delete All", role: .destructive) { model.deleteAll() }
        } message: {
            Text("You can’t get them back.")
        }
    }

    private var firstDictation: some View {
        EmptyNote(icon: "waveform", title: "Say something", text: "Click into any app where you can type. \(options.holdsToTalk ? "Hold" : "Press") a key, speak, and paste the text with ⌘V.") {
            HStack(spacing: 22) {
                ForEach(ShortcutAction.allCases.filter { $0.language != nil }, id: \.self) { action in
                    HStack(spacing: 9) {
                        Keycap(name: options.shortcut(for: action)?.name ?? "")
                        Text(action.language?.name ?? "").font(Theme.sans(13.5)).foregroundStyle(Theme.text)
                    }
                }
            }
            .padding(.top, 10)
        }
    }

    private var nothingFound: some View {
        EmptyNote(icon: "magnifyingglass", title: "Nothing found", text: "No dictation contains “\(model.search)”.") {}
    }
}

private struct DictationCard: View {
    let dictation: SavedDictation
    let delete: (SavedDictation) -> Void
    @Environment(\.accent) private var accent
    @StateObject private var isHovered = Local(false)
    @StateObject private var isCopied = Local(false)

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(dictation.text).font(Theme.sans(14.5)).foregroundStyle(Theme.text).lineSpacing(4).textSelection(.enabled)
            HStack(spacing: 9) {
                Text(dictation.date.formatted(date: .omitted, time: .shortened)).font(Theme.mono(11.5)).foregroundStyle(Theme.muted)
                Tag(text: dictation.language.name)
                Spacer()
                IconButton(name: "Delete", icon: "trash") { delete(dictation) }.opacity(isHovered.value ? 1 : 0)
                IconButton(name: "Copy", icon: isCopied.value ? "checkmark" : "doc.on.doc", color: isCopied.value ? accent.text : Theme.muted, action: copy)
            }
            .frame(height: 22)
            .padding(.trailing, -7)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .card()
        .onHover { isHovered.value = $0 }
    }

    private func copy() {
        Clipboard.copy(dictation.text)
        isCopied.value = true
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.5) { isCopied.value = false }
    }
}
