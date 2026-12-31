import SwiftUI
import TomCore

struct DictationsPane: View {
    @ObservedObject var model: DictationsModel
    @ObservedObject var options: OptionsModel

    var body: some View {
        content
            .navigationTitle("Dictations")
            .searchable(text: $model.search, prompt: "Search dictations")
            .toolbar {
                Button("Delete All…", systemImage: "trash") { model.isConfirmingDeleteAll = true }
                    .disabled(model.isEmpty)
            }
            .confirmationDialog("Delete all dictations?", isPresented: $model.isConfirmingDeleteAll) {
                Button("Delete All", role: .destructive) { model.deleteAll() }
            } message: {
                Text("You can’t get them back.")
            }
    }

    @ViewBuilder private var content: some View {
        if let problem = model.problem {
            ProblemLabel(text: problem).padding()
        } else if model.isEmpty {
            FirstSteps(options: options)
        } else if model.days.isEmpty {
            ContentUnavailableView.search(text: model.search)
        } else {
            List(model.days) { day in
                Section(DayName.of(day.id)) {
                    ForEach(day.dictations) { DictationRow(dictation: $0, delete: model.delete) }
                }
            }
        }
    }
}

enum DayName {
    static func of(_ day: Date) -> String {
        if Calendar.current.isDateInToday(day) { return "Today" }
        if Calendar.current.isDateInYesterday(day) { return "Yesterday" }
        return day.formatted(date: .long, time: .omitted)
    }
}

private struct DictationRow: View {
    let dictation: SavedDictation
    let delete: (SavedDictation) -> Void

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 12) {
            VStack(alignment: .leading, spacing: 3) {
                Text(dictation.text).textSelection(.enabled)
                Text("\(dictation.date.formatted(date: .omitted, time: .shortened)) · \(dictation.language.name)")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            Spacer()
            Button("Copy", systemImage: "doc.on.doc") { Clipboard.copy(dictation.text) }
                .labelStyle(.iconOnly)
                .buttonStyle(.borderless)
                .help("Copy")
        }
        .padding(.vertical, 5)
        .contextMenu {
            Button("Copy") { Clipboard.copy(dictation.text) }
            Button("Delete", role: .destructive) { delete(dictation) }
        }
    }
}

/// What a new user sees.
private struct FirstSteps: View {
    @ObservedObject var options: OptionsModel

    var body: some View {
        ContentUnavailableView {
            Label("No dictations yet", systemImage: "mic")
        } description: {
            Text("Hold \(options.shortcut(for: .dictateEnglish).name) and speak English, or \(options.shortcut(for: .dictateTanglish).name) for Tanglish. Let go, then press ⌘V to paste the text.")
        } actions: {
            if options.microphoneAccess == .undetermined {
                Button("Allow the Microphone…") { options.askForMicrophone() }
            } else if options.microphoneAccess == .denied {
                Button("Open Microphone Settings…") { PrivacySettings.open(.microphone) }
            }
        }
    }
}
