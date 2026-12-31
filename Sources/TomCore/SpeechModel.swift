import CryptoKit
import Foundation

/// The file that lets Tom understand a language. It is downloaded once and then stays on the Mac.
public struct SpeechModel: Sendable {
    public let language: Language
    /// Bytes to download. The file takes slightly more once it is unpacked.
    public let downloadSize: Int
    private let name: String
    private let checksum: String

    public static func of(_ language: Language) -> SpeechModel {
        switch language {
        case .english:
            SpeechModel(
                language: language, downloadSize: 33_400_935, name: "en-ru-uk.tzf",
                checksum: "78ab8bfdf294829dcc804ec9403283bb9ce4e69483ea59812c49ea5934b7ee69"
            )
        case .tanglish:
            SpeechModel(
                language: language, downloadSize: 38_749_394, name: "ta-te-kn-ml.tzf",
                checksum: "f00f25e36f8c93b2fa5dc013551082da6084efc23154eab9f60aaf35500659e4"
            )
        }
    }

    /// The publisher's own copy, fixed to one version.
    public var source: URL {
        URL(string: "https://huggingface.co/TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models/\(name).gz")!
    }

    public var file: URL { Self.folder.appending(path: name) }
    public var isInstalled: Bool { FileManager.default.fileExists(atPath: file.path) }

    private static let folder = Storage.folder.appending(path: "Models")

    /// Unpacks the download and puts it in place, once it is certain that every byte is right.
    public func install(from download: URL) throws {
        try Storage.createFolder(at: Self.folder)
        let workplace = try FileManager.default.url(
            for: .itemReplacementDirectory, in: .userDomainMask, appropriateFor: file, create: true)
        defer { try? FileManager.default.removeItem(at: workplace) }
        let unpacked = workplace.appending(path: name)
        try unpack(download, to: unpacked)
        guard try Self.checksum(of: unpacked) == checksum else { throw Failure("The download was damaged. Please try again.") }
        _ = try FileManager.default.replaceItemAt(file, withItemAt: unpacked)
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
        while let part = try handle.read(upToCount: 1 << 20), !part.isEmpty { hash.update(data: part) }
        return hash.finalize().map { String(format: "%02x", $0) }.joined()
    }
}
