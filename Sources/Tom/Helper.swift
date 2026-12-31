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
                guard startsAfterAsking else { end(.microphoneAllowed) }
                DispatchQueue.main.async { work = start() }
            }
        default:
            end(.microphoneOff)
        }
    }

    private static var work: AnyObject?

    /// Only Tom itself may start a recording. Otherwise any other program could use the microphone through Tom.
    static func requireStartedByTom() {
        guard path(of: getppid()) == path(of: getpid()) else {
            report(.problem("Tom was moved or updated while it was open. Quit it and open it again."))
            exit(77)
        }
    }

    /// As the kernel knows it. Other ways to ask can write the same path differently, such as without its /private.
    private static func path(of process: pid_t) -> String {
        var path = [CChar](repeating: 0, count: Int(MAXPATHLEN) * 4)
        proc_pidpath(process, &path, UInt32(path.count))
        return String(cString: path)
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
