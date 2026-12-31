import Foundation
import TomCore

/// The user's own words.
final class VocabularyModel: ObservableObject {
    @Published private(set) var vocabulary = Vocabulary()
    @Published private(set) var problem: String?
    @Published var text = ""
    @Published var mistakes = ""
    /// The word that the user is changing. Otherwise the form adds a new one.
    @Published private(set) var changing: VocabularyWord?
    /// Texts that are already on the screen may contain a mistake that Tom can correct now.
    var onChange: () -> Void = {}

    private let store: VocabularyStore

    init(store: VocabularyStore = .standard) {
        self.store = store
        do {
            vocabulary = try store.load()
        } catch {
            store.setDamagedFileAside()
            problem = "Your vocabulary was damaged, so Tom started a new one. The old file is in Tom’s folder."
        }
    }

    func add(_ text: String, insteadOf mistakes: [String]) {
        var changed = vocabulary
        changed.add(text, insteadOf: mistakes, isOrdinary: OrdinaryWords.contains(text.lowercased()))
        save(changed)
    }

    func delete(_ word: VocabularyWord) {
        var changed = vocabulary
        changed.remove(word.id)
        save(changed)
        if changing?.id == word.id { clearForm() }
    }

    // MARK: - Form

    var canSubmit: Bool { !text.trimmingCharacters(in: .whitespaces).isEmpty }

    func submit() {
        guard canSubmit else { return }
        var changed = vocabulary
        if let changing { changed.remove(changing.id) }
        changed.add(
            text, insteadOf: mistakes.split(separator: ",").map(String.init), isOrdinary: OrdinaryWords.contains(text.lowercased()))
        save(changed)
        if problem == nil { clearForm() }
    }

    func beginChanging(_ word: VocabularyWord) {
        changing = word
        text = word.text
        mistakes = word.mistakes.joined(separator: ", ")
    }

    func clearForm() {
        (text, mistakes, changing) = ("", "", nil)
    }

    private func save(_ changed: Vocabulary) {
        do {
            try store.save(changed.words)
            vocabulary = changed
            problem = nil
            onChange()
        } catch {
            problem = "Tom couldn’t save your vocabulary: \(error.localizedDescription)"
        }
    }
}
