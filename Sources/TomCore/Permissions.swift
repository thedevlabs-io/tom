import AVFAudio
import CoreGraphics
import Foundation

/// What macOS allows Tom right now. It gives a process the same answer for as long as that lives, so a new one asks.
public struct Permissions: Equatable, Sendable {
    public enum Microphone: Int32, Sendable { case allowed, notAsked, refused }

    public let microphone: Microphone
    public let canPaste: Bool

    /// Calls back on the main queue.
    public static func check(_ use: @escaping (Permissions) -> Void) {
        let process = Process()
        process.executableURL = Bundle.main.executableURL
        process.arguments = ["--permissions"]
        process.terminationHandler = { process in
            guard let permissions = Permissions(code: process.terminationStatus) else { return }
            DispatchQueue.main.async { use(permissions) }
        }
        try? process.run()
    }

    /// What the new process does: it answers with its exit status.
    public static func answer() -> Never {
        exit(now.code)
    }

    /// What macOS told this process, which may be out of date.
    public static var now: Permissions {
        let microphone: Microphone = switch AVAudioApplication.shared.recordPermission {
        case .granted: .allowed
        case .undetermined: .notAsked
        default: .refused
        }
        return Permissions(microphone: microphone, canPaste: CGPreflightPostEventAccess())
    }

    init(microphone: Microphone, canPaste: Bool) {
        self.microphone = microphone
        self.canPaste = canPaste
    }

    /// Between 10 and 15, so that it can't be mistaken for a process that failed.
    var code: Int32 { 10 + microphone.rawValue * 2 + (canPaste ? 1 : 0) }

    init?(code: Int32) {
        guard (10...15).contains(code), let microphone = Microphone(rawValue: (code - 10) / 2) else { return nil }
        self.init(microphone: microphone, canPaste: code % 2 == 1)
    }
}
