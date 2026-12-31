import Foundation

/// How Tom starts its engine for the bigger models.
public struct EngineStart: Codable, Sendable {
    public let model: String
    public let voiceDetector: String
    public let language: String
    public let vocabulary: [String]
    /// Whether it uses the model once before it says that it is ready.
    public let warmsUp: Bool

    public init(model: String, voiceDetector: String, language: String, vocabulary: [String], warmsUp: Bool) {
        self.model = model
        self.voiceDetector = voiceDetector
        self.language = language
        self.vocabulary = vocabulary
        self.warmsUp = warmsUp
    }
}

public enum EngineAnswer: Codable, Equatable, Sendable {
    case ready
    case words([RecognisedWord])
    case problem(String)
}

/// What goes between Tom and its engine. Every message says first how many bytes it has.
///
/// The start goes this way too, and not as an argument: every user of the Mac can see those, and it has the user's words.
public enum EnginePipe {
    public static func write(_ start: EngineStart, to file: FileHandle) throws {
        try write(JSONEncoder().encode(start), to: file)
    }

    public static func readStart(from file: FileHandle) throws -> EngineStart? {
        try read(from: file).map { try JSONDecoder().decode(EngineStart.self, from: $0) }
    }

    public static func write(_ samples: [Float], to file: FileHandle) throws {
        try write(samples.withUnsafeBytes { Data($0) }, to: file)
    }

    public static func readSound(from file: FileHandle) throws -> [Float]? {
        try read(from: file).map { data in
            [Float](unsafeUninitializedCapacity: data.count / MemoryLayout<Float>.size) { samples, count in
                count = data.copyBytes(to: samples) / MemoryLayout<Float>.size
            }
        }
    }

    /// If nobody reads the answer any more, the engine is about to end anyway.
    public static func write(_ answer: EngineAnswer, to file: FileHandle) {
        try? write(JSONEncoder().encode(answer), to: file)
    }

    public static func readAnswer(from file: FileHandle) throws -> EngineAnswer? {
        try read(from: file).map { try JSONDecoder().decode(EngineAnswer.self, from: $0) }
    }

    private static func write(_ message: Data, to file: FileHandle) throws {
        try file.write(contentsOf: withUnsafeBytes(of: UInt32(message.count)) { Data($0) } + message)
    }

    /// Returns nil once the other side has closed the pipe.
    private static func read(from file: FileHandle) throws -> Data? {
        guard let count = try bytes(4, from: file) else { return nil }
        return try bytes(Int(count.withUnsafeBytes { $0.loadUnaligned(as: UInt32.self) }), from: file)
    }

    private static func bytes(_ count: Int, from file: FileHandle) throws -> Data? {
        var data = Data()
        while data.count < count {
            guard let part = try file.read(upToCount: count - data.count), !part.isEmpty else { return nil }
            data += part
        }
        return data
    }
}
