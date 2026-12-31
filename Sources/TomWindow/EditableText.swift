import SwiftUI
import TomCore

/// A text that the user can correct where it stands.
struct EditableText: View {
    let text: String
    @ObservedObject var edit: TextEdit
    @FocusState private var isFocused: Bool

    var body: some View {
        if edit.draft == nil {
            Self.plain(text)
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

    static func plain(_ text: String) -> some View {
        Text(text).font(Theme.sans(14.5)).foregroundStyle(Theme.text).lineSpacing(4).textSelection(.enabled)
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
    private static let mostOffers = 3
    private var original = ""
    private var save: (String) -> Bool = { _ in true }
    var onOpenOrClose: () -> Void = {}

    /// `save` returns whether it worked. Otherwise the text stays open, so that nothing is lost.
    func begin(_ text: String, save: @escaping (String) -> Bool) {
        original = text
        self.save = save
        draft = text
        onOpenOrClose()
    }

    /// The text field hands over its text once more while it closes, which must not open it again.
    func type(_ text: String) {
        if draft != nil { draft = text }
    }

    func finish() {
        guard let text = draft?.trimmingCharacters(in: .whitespacesAndNewlines) else { return }
        guard text != original else { return cancel() }
        guard save(text) else { return }
        draft = nil
        updateOffers(with: Correction.all(from: original, to: text))
        onOpenOrClose()
    }

    /// Saves what the user typed before something else takes its place. Returns whether nothing is open any more. An empty
    /// text would delete the original, and that takes a click on Save.
    func leave() -> Bool {
        if draft?.allSatisfy(\.isWhitespace) == true { cancel() } else { finish() }
        return draft == nil
    }

    /// The last offers stay, because the user may go straight on to the next text. If they corrected a correction, the offer
    /// follows.
    private func updateOffers(with changes: [Correction]) {
        let last = corrections.compactMap { offer in
            guard !changes.contains(where: { $0.mistake == offer.mistake }) else { return nil as Correction? }
            guard let change = changes.first(where: { $0.mistake == offer.correction }) else { return offer }
            return Correction(mistake: offer.mistake, correction: change.correction, startsSentence: change.startsSentence)
        }
        let offers = (changes + last).filter { $0.mistake != $0.correction && !OrdinaryWords.explain($0) }
        corrections = Array(offers.prefix(Self.mostOffers))
    }

    func cancel() {
        draft = nil
        onOpenOrClose()
    }

    func forget(_ correction: Correction) {
        corrections.removeAll { $0 == correction }
    }
}
