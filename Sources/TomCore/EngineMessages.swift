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

/// What the engine answers, one line each.
public enum EngineAnswer: Codable, Equatable, Sendable {
    case ready
    case words([RecognisedWord])
    case problem(String)
}

/// Sound on its way to the engine: the number of samples, and then the samples.
public enum EngineSound {
    public static func write(_ samples: [Float], to file: FileHandle) throws {
        let count = withUnsafeBytes(of: UInt32(samples.count)) { Data($0) }
        try file.write(contentsOf: count + samples.withUnsafeBytes { Data($0) })
    }

    /// Returns nil once Tom has closed its side.
    public static func read(from file: FileHandle) throws -> [Float]? {
        guard let count = try bytes(4, from: file) else { return nil }
        let length = Int(count.withUnsafeBytes { $0.loadUnaligned(as: UInt32.self) })
        guard let data = try bytes(length * MemoryLayout<Float>.size, from: file) else { return nil }
        return [Float](unsafeUninitializedCapacity: length) { samples, used in
            used = data.copyBytes(to: samples) / MemoryLayout<Float>.size
        }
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
