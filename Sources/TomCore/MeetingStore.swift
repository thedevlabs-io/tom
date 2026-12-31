import Foundation

/// The meetings Tom keeps. Each has a folder with its details and its lines.
public struct MeetingStore: Sendable {
    public static let standard = MeetingStore(folder: Storage.folder.appending(path: "Meetings"))

    private let folder: URL

    public init(folder: URL) {
        self.folder = folder
    }

    /// Newest first, with the folders that Tom can't read.
    public func all() throws -> (meetings: [Meeting], unreadable: [URL]) {
        guard FileManager.default.fileExists(atPath: folder.path) else { return ([], []) }
        var meetings: [Meeting] = [], unreadable: [URL] = []
        for item in try FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil, options: .skipsHiddenFiles) {
            if let data = try? Data(contentsOf: item.appending(path: Self.details)), let meeting = try? JSONDecoder().decode(Meeting.self, from: data) {
                meetings.append(meeting)
            } else {
                unreadable.append(item)
            }
        }
        return (meetings.sorted { $0.start > $1.start }, unreadable)
    }

    /// Adds the meeting, or saves its new title.
    public func save(_ meeting: Meeting) throws {
        try Storage.createFolder(at: folder(of: meeting.id))
        try JSONEncoder().encode(meeting).write(to: folder(of: meeting.id).appending(path: Self.details), options: .atomic)
    }

    public func delete(_ id: Meeting.ID) throws {
        try FileManager.default.removeItem(at: folder(of: id))
    }

    /// Lines are written one by one, so that a crash loses nothing that was already recognised.
    public func add(_ lines: [MeetingLine], to id: Meeting.ID) throws {
        let file = folder(of: id).appending(path: Self.lines)
        if !FileManager.default.fileExists(atPath: file.path) { try Data().write(to: file) }
        let handle = try FileHandle(forWritingTo: file)
        defer { try? handle.close() }
        try handle.seekToEnd()
        for line in lines { try handle.write(contentsOf: JSONEncoder().encode(line) + Data("\n".utf8)) }
    }

    public func lines(of id: Meeting.ID) throws -> [MeetingLine] {
        let file = folder(of: id).appending(path: Self.lines)
        guard FileManager.default.fileExists(atPath: file.path) else { return [] }
        // The last line may still be on its way.
        return try Data(contentsOf: file).split(separator: UInt8(ascii: "\n"))
            .compactMap { try? JSONDecoder().decode(MeetingLine.self, from: $0) }
    }

    public func edits(of id: Meeting.ID) throws -> [MeetingEdit] {
        let file = folder(of: id).appending(path: Self.edits)
        guard FileManager.default.fileExists(atPath: file.path) else { return [] }
        return try JSONDecoder().decode([MeetingEdit].self, from: Data(contentsOf: file))
    }

    /// Keeps the edit beside the lines, which the recording may still be adding to.
    public func add(_ edit: MeetingEdit, to id: Meeting.ID) throws {
        let others = try edits(of: id).filter { !edit.covers($0.speaker, at: $0.start) }
        try JSONEncoder().encode(others + [edit]).write(to: folder(of: id).appending(path: Self.edits), options: .atomic)
    }

    /// Marks the meeting as being recorded for as long as this process lives.
    public func markAsRecording(_ id: Meeting.ID) {
        flock(open(folder(of: id).appending(path: Self.recording).path, O_CREAT | O_RDWR, 0o600), LOCK_EX)
    }

    public func isRecording(_ id: Meeting.ID) -> Bool {
        let mark = open(folder(of: id).appending(path: Self.recording).path, O_RDWR)
        guard mark >= 0 else { return false }
        defer { close(mark) }
        return flock(mark, LOCK_EX | LOCK_NB) != 0
    }

    private func folder(of id: Meeting.ID) -> URL { folder.appending(path: id.uuidString) }

    private static let details = "meeting.json"
    private static let lines = "lines.jsonl"
    private static let edits = "edits.json"
    private static let recording = "recording"
}
