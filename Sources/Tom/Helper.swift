import AVFAudio
import Foundation
import TomCore

/// What dictations and meetings have in common. Each runs in its own process, reports on standard output, and stops when
/// its standard input closes.
enum Helper {
    static func report(_ event: HelperEvent) {
        // The menu bar app may have quit. The text or meeting still has to be saved.
        try? FileHandle.standardOutput.write(contentsOf: Data((event.line + "\n").utf8))
    }

    static func end(_ event: HelperEvent) -> Never {
        report(event)
        _exit(0)
    }

    /// Starts the work once the microphone is allowed. After asking for it, a meeting starts, but a dictation doesn't:
    /// its key was let go long ago.
    static func runWithMicrophone(startsAfterAsking: Bool, _ start: @escaping () -> AnyObject) {
        switch AVAudioApplication.shared.recordPermission {
        case .granted:
            work = start()
        case .undetermined:
            report(.askingForMicrophone)
            AVAudioApplication.requestRecordPermission { isAllowed in
                guard isAllowed else { end(.microphoneOff) }
                guard startsAfterAsking else { _exit(0) }
                DispatchQueue.main.async { work = start() }
            }
        default:
            end(.microphoneOff)
        }
    }

    private static var work: AnyObject?

    /// Only Tom itself may start a recording. Otherwise any other program could use the microphone through Tom.
    static func requireStartedByTom() {
        var path = [CChar](repeating: 0, count: Int(MAXPATHLEN) * 4)
        proc_pidpath(getppid(), &path, UInt32(path.count))
        guard String(cString: path) == Bundle.main.executableURL?.resolvingSymlinksInPath().path else { exit(77) }
    }

    /// Calls back on the main queue.
    static func whenAskedToStop(_ stop: @escaping () -> Void) {
        FileHandle.standardInput.readabilityHandler = { input in
            guard input.availableData.isEmpty else { return }
            input.readabilityHandler = nil
            DispatchQueue.main.async(execute: stop)
        }
    }
}
