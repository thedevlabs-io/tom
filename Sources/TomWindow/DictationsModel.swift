import Foundation
import TomCore

final class DictationsModel: ObservableObject {
    struct Day: Identifiable {
        let id: Date
        let dictations: [SavedDictation]
    }

    @Published var search = ""
    @Published var isConfirmingDeleteAll = false
    @Published private(set) var problem: String?
    @Published private var dictations: [SavedDictation] = []
    /// What the user is correcting, also while they look at another page.
    let edit = TextEdit()
    @Published private(set) var editedID: SavedDictation.ID?

    private let history: DictationHistory

    init(history: DictationHistory = .standard) {
        self.history = history
        attempt { try history.deleteOld(keeping: Settings().historyLength) }
    }

    var isEmpty: Bool { dictations.isEmpty }
    var fileSetAside: URL? { history.fileSetAside }

    /// Newest first.
    var days: [Day] {
        let found = search.isEmpty ? dictations : dictations.filter { $0.text.localizedStandardContains(search) }
        return Dictionary(grouping: found) { Calendar.current.startOfDay(for: $0.date) }
            .map { Day(id: $0.key, dictations: $0.value) }
            .sorted { $0.id > $1.id }
    }

    func load() {
        attempt {}
    }

    func delete(_ dictation: SavedDictation) {
        if editedID == dictation.id { edit.cancel() }
        attempt { try history.delete(dictation.id) }
    }

    func correct(_ dictation: SavedDictation) {
        guard edit.draft == nil || editedID != dictation.id, edit.leave() else { return }
        editedID = dictation.id
        edit.begin(dictation.text) { [unowned self] in change($0, of: dictation) }
    }

    /// Without any text, there is nothing left to keep.
    func change(_ text: String, of dictation: SavedDictation) -> Bool {
        attempt { text.isEmpty ? try history.delete(dictation.id) : try history.change(text, of: dictation.id) }
    }

    func deleteAll() {
        edit.cancel()
        attempt { try history.deleteAll() }
    }

    @discardableResult private func attempt(_ change: () throws -> Void) -> Bool {
        do {
            try change()
            dictations = try history.all()
            problem = nil
            return true
        } catch {
            problem = "Tom can’t open your dictations: \(error.localizedDescription)"
            return false
        }
    }
}
