import SwiftUI
import TomCore

/// A text that the user can correct where it stands.
struct EditableText: View {
    let text: String
    @ObservedObject var edit: TextEdit
    @FocusState private var isFocused: Bool

    var body: some View {
        if edit.draft == nil {
            Text(text).font(Theme.sans(14.5)).foregroundStyle(Theme.text).lineSpacing(4).textSelection(.enabled)
        } else {
            VStack(alignment: .leading, spacing: 12) {
                TextField("Text", text: Binding(get: { edit.draft ?? "" }, set: edit.type), axis: .vertical)
                    .textFieldStyle(.plain).labelsHidden()
                    .font(Theme.sans(14.5)).foregroundStyle(Theme.text).lineSpacing(4)
                    .focused($isFocused)
                    .onSubmit(edit.finish)
                    .onExitCommand(perform: edit.cancel)
                HStack(spacing: 8) {
                    Button("Save", action: edit.finish).buttonStyle(FilledButton())
                    Button("Cancel", action: edit.cancel).buttonStyle(QuietButton())
                }
            }
            .onAppear { isFocused = true }
        }
    }
}

/// Offers to remember the words that the user has just replaced.
struct LearnedWords: View {
    @ObservedObject var edit: TextEdit
    @EnvironmentObject private var vocabulary: VocabularyModel

    var body: some View {
        ForEach(edit.corrections, id: \.mistake) { correction in
            HStack(spacing: 8) {
                Text("Always write “\(correction.correction)” instead of “\(correction.mistake)”?")
                    .font(Theme.sans(12.5)).foregroundStyle(Theme.muted)
                Button("Always") {
                    vocabulary.add(correction.correction, insteadOf: [correction.mistake])
                    edit.forget(correction)
                }
                .buttonStyle(QuietButton())
                IconButton(name: "Not now", icon: "xmark") { edit.forget(correction) }
            }
        }
    }
}

final class TextEdit: ObservableObject {
    @Published var draft: String?
    @Published private(set) var corrections: [Correction] = []
    private var original = ""
    private var save: (String) -> Void = { _ in }

    func begin(_ text: String, save: @escaping (String) -> Void) {
        original = text
        self.save = save
        corrections = []
        draft = text
    }

    /// The text field hands over its text once more while it closes, which must not open it again.
    func type(_ text: String) {
        if draft != nil { draft = text }
    }

    func finish() {
        guard let text = draft?.trimmingCharacters(in: .whitespacesAndNewlines) else { return }
        draft = nil
        guard text != original else { return }
        save(text)
        corrections = Correction.all(from: original, to: text)
    }

    func cancel() {
        draft = nil
    }

    func forget(_ correction: Correction) {
        corrections.removeAll { $0 == correction }
    }
}
