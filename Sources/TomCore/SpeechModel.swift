import CryptoKit
import Foundation

/// A file that lets Tom understand a language. It is downloaded once and then stays on the Mac.
public struct SpeechModel: Identifiable, Equatable, Sendable {
    public enum Engine: Sendable {
        case tinyasr
        /// Bigger models, which run in a process of their own (`EngineProcess`).
        case transcribe
    }

    public let id: String
    public let name: String
    public let language: Language
    public let engine: Engine
    /// Bytes to download.
    public let downloadSize: Int
    /// What it is best at, for the ones that are worth choosing.
    public let suggestion: String?
    /// How many of 100 words it got wrong in our test.
    public let mistakes: Int
    /// In gigabytes, while the user speaks. The bigger models also need their whole file in memory.
    public let memory: Double
    /// Where its publisher keeps it, fixed to one version.
    let address: String
    let checksum: String
    /// What the user should know before they choose it.
    public var drawback: String?

    public static func of(_ language: Language) -> [SpeechModel] { all.filter { $0.language == language } }

    public static func with(id: String) -> SpeechModel? { all.first { $0.id == id } }

    /// The first one of each language is the one that Tom starts with. The mistakes come from 104 dictations of 45 seconds,
    /// joined from FLEURS recordings, and the memory from an M4 Pro.
    public static let all = [
        SpeechModel(
            id: "tinyasr-en", name: "TinyASR", language: .english, engine: .tinyasr, downloadSize: 33_400_935,
            suggestion: "Lightest", mistakes: 9, memory: 0.1,
            address: tinyasr + "en-ru-uk.tzf.gz", checksum: "78ab8bfdf294829dcc804ec9403283bb9ce4e69483ea59812c49ea5934b7ee69"
        ),
        SpeechModel(
            id: "cohere-2-nano", name: "Cohere Transcribe 2 Nano", language: .english, engine: .transcribe,
            downloadSize: 385_788_960, suggestion: "Best balance", mistakes: 6, memory: 0.6,
            address: "handy-computer/cohere-transcribe-2.0-nano-gguf/resolve/e964315c3683c5c767418452ccce0819f455ac11/cohere-transcribe-2.0-nano-Q5_K_M.gguf",
            checksum: "b4777c482d026ef4f9b9df26692e41abf0a214cf4324ebbee86756e97c16286f"
        ),
        SpeechModel(
            id: "cohere-2", name: "Cohere Transcribe 2", language: .english, engine: .transcribe,
            downloadSize: 1_404_711_296, suggestion: "Most accurate", mistakes: 5, memory: 1.7,
            address: "handy-computer/cohere-transcribe-2.0-gguf/resolve/c5ee570b152bafdede71a08da15a10526d889209/cohere-transcribe-2.0-Q4_K_M.gguf",
            checksum: "27ce7f9d9a69bf00353e8d69a17a4a79f070fad993a3e836ab76514589da8890"
        ),
        SpeechModel(
            id: "parakeet-unified", name: "Parakeet Unified", language: .english, engine: .transcribe,
            downloadSize: 477_274_496, suggestion: nil, mistakes: 7, memory: 0.7,
            address: "handy-computer/parakeet-unified-en-0.6b-gguf/resolve/843b1b175ace04f5a89d379c79e2518c0d065b25/parakeet-unified-en-0.6b-Q4_K_M.gguf",
            checksum: "a8bf3de2b393bd14ead5a858c3748d5e3b07a20fdeabdd3b498fba4f463fa929"
        ),
        SpeechModel(
            id: "parakeet-3", name: "Parakeet v3", language: .english, engine: .transcribe,
            downloadSize: 485_425_504, suggestion: nil, mistakes: 7, memory: 0.8,
            address: "handy-computer/parakeet-tdt-0.6b-v3-gguf/resolve/d8d8c32cb2017c57e5307767343e97870f8a7f53/parakeet-tdt-0.6b-v3-Q4_K_M.gguf",
            checksum: "b68557be1e3c40207fd7c4bd9d63f1d3316b963f15325bfb0cc16a8bb0ffd181",
            drawback: "Sometimes writes a short answer in another language."
        ),
        SpeechModel(
            id: "whisper-turbo", name: "Whisper Large v3 Turbo", language: .english, engine: .transcribe,
            downloadSize: 619_628_096, suggestion: "Best with vocabulary", mistakes: 6, memory: 0.9,
            address: "handy-computer/whisper-large-v3-turbo-gguf/resolve/18ada752005f5fddef499256f9a458d0b37a203a/whisper-large-v3-turbo-Q5_K_M.gguf",
            checksum: "06fc9923c09fb3ae878ea12c34d1be3ed18fad039ab14b4b045c7b6c40af56b2", drawback: "Slower than the others."
        ),
        SpeechModel(
            id: "tinyasr-ta", name: "TinyASR", language: .tanglish, engine: .tinyasr, downloadSize: 38_749_394,
            suggestion: nil, mistakes: 26, memory: 0.1,
            address: tinyasr + "ta-te-kn-ml.tzf.gz", checksum: "f00f25e36f8c93b2fa5dc013551082da6084efc23154eab9f60aaf35500659e4"
        ),
    ]

    private static let tinyasr = "TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models/"

    public var source: URL { URL(string: "https://huggingface.co/" + address)! }

    /// What has arrived of a download that isn't complete yet.
    public var part: URL { Self.folder.appending(path: source.lastPathComponent + ".part") }

    /// From 0 to 1, or nil without a download to continue.
    public var partProgress: Double? {
        guard let size = try? FileManager.default.attributesOfItem(atPath: part.path)[.size] as? Int, size > 0 else { return nil }
        return min(1, Double(size) / Double(downloadSize))
    }

    private var isCompressed: Bool { source.pathExtension == "gz" }
    public var file: URL { Self.folder.appending(path: (isCompressed ? source.deletingPathExtension() : source).lastPathComponent) }
    public var isInstalled: Bool { FileManager.default.fileExists(atPath: file.path) }

    private static let folder = Storage.folder.appending(path: "Models")

    public static func createFolder() throws {
        try Storage.createFolder(at: folder)
    }

    /// Puts the complete download in place, once it is certain that every byte is right. Until then the download stays where
    /// it is, so that it isn't lost if Tom is closed meanwhile.
    public func install() throws {
        let workplace = try FileManager.default.url(
            for: .itemReplacementDirectory, in: .userDomainMask, appropriateFor: file, create: true)
        defer { try? FileManager.default.removeItem(at: workplace) }
        let ready = isCompressed ? workplace.appending(path: file.lastPathComponent) : part
        do {
            if isCompressed { try unpack(part, to: ready) }
            guard try Self.checksum(of: ready) == checksum else { throw Failure("The download was damaged. Please try again.") }
        } catch {
            // Continuing with a damaged file would never help.
            try? FileManager.default.removeItem(at: part)
            throw error
        }
        _ = try FileManager.default.replaceItemAt(file, withItemAt: ready)
        try? FileManager.default.removeItem(at: part)
    }

    public func remove() throws {
        try FileManager.default.removeItem(at: file)
    }

    private func unpack(_ download: URL, to destination: URL) throws {
        try Data().write(to: destination)
        let gunzip = Process()
        gunzip.executableURL = URL(filePath: "/usr/bin/gunzip")
        gunzip.standardInput = try FileHandle(forReadingFrom: download)
        gunzip.standardOutput = try FileHandle(forWritingTo: destination)
        try gunzip.run()
        gunzip.waitUntilExit()
        guard gunzip.terminationStatus == 0 else {
            throw Failure("Tom couldn’t unpack the download. Check that this Mac has some free space, and try again.")
        }
    }

    private static func checksum(of file: URL) throws -> String {
        let handle = try FileHandle(forReadingFrom: file)
        defer { try? handle.close() }
        var hash = SHA256()
        // A pool for each part, or a file of a gigabyte would stay in memory until the end.
        while try autoreleasepool(invoking: {
            guard let part = try handle.read(upToCount: 1 << 20), !part.isEmpty else { return false }
            hash.update(data: part)
            return true
        }) {}
        return hash.finalize().map { String(format: "%02x", $0) }.joined()
    }
}
