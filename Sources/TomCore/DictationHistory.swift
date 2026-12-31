import Foundation

public struct SavedDictation: Codable, Identifiable, Equatable, Sendable {
    public let id: UUID
    public let date: Date
    public let language: Language
    public var text: String

    public init(id: UUID = UUID(), date: Date = .now, language: Language, text: String) {
        self.id = id
        self.date = date
        self.language = language
        self.text = text
    }
}

/// How long dictations are kept, in days.
public enum HistoryLength: Int, CaseIterable, Sendable {
    case nothing = 0
    case week = 7
    case month = 30
    case forever = -1

    public var name: String {
        switch self {
        case .nothing: "Don’t keep them"
        case .week: "For 7 days"
        case .month: "For 30 days"
        case .forever: "Until I delete them"
        }
    }

    func includes(_ date: Date, now: Date) -> Bool {
        self == .forever || now.timeIntervalSince(date) < Double(rawValue) * 86_400
    }
}

/// The dictations Tom keeps, oldest first in the file.
public struct DictationHistory: Sendable {
    public static let standard = DictationHistory(folder: Storage.folder)

    private let folder: URL
    private var file: URL { folder.appending(path: "dictations.json") }
    private var damagedFile: URL { folder.appending(path: "dictations (damaged).json") }

    public init(folder: URL) {
        self.folder = folder
    }

    /// Newest first.
    public func all() throws -> [SavedDictation] {
        try Storage.locked(folder) { try read() }.reversed()
    }

    public func add(_ dictation: SavedDictation, keeping length: HistoryLength) throws {
        try change(keeping: length, now: dictation.date) { $0.append(dictation) }
    }

    public func delete(_ id: SavedDictation.ID) throws {
        try change { $0.removeAll { $0.id == id } }
    }

    public func change(_ text: String, of id: SavedDictation.ID) throws {
        try change { dictations in
            for index in dictations.indices where dictations[index].id == id { dictations[index].text = text }
        }
    }

    public func deleteAll() throws {
        try change { $0.removeAll() }
    }

    /// How many dictations a shorter history would delete.
    public func countOld(keeping length: HistoryLength) throws -> Int {
        try all().filter { !length.includes($0.date, now: .now) }.count
    }

    /// The old file, if Tom couldn't read it and had to start again.
    public var fileSetAside: URL? { FileManager.default.fileExists(atPath: damagedFile.path) ? damagedFile : nil }

    public func deleteOld(keeping length: HistoryLength) throws {
        try change(keeping: length) { _ in }
    }

    private func change(
        keeping length: HistoryLength = .forever, now: Date = .now, _ edit: (inout [SavedDictation]) -> Void
    ) throws {
        try Storage.locked(folder) {
            var dictations = try read()
            edit(&dictations)
            dictations.removeAll { !length.includes($0.date, now: now) }
            try JSONEncoder().encode(dictations).write(to: file, options: .atomic)
        }
    }

    private func read() throws -> [SavedDictation] {
        guard FileManager.default.fileExists(atPath: file.path) else { return [] }
        let data = try Data(contentsOf: file)
        do {
            return try JSONDecoder().decode([SavedDictation].self, from: data)
        } catch is DecodingError {
            _ = try FileManager.default.replaceItemAt(damagedFile, withItemAt: file)
            return []
        }
    }
}
