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

    /// Runs the work once the user has allowed the microphone, and doesn't return.
    static func runWithMicrophone(_ start: () -> AnyObject) {
        switch AVAudioApplication.shared.recordPermission {
        case .granted:
            let work = start()
            withExtendedLifetime(work) { RunLoop.main.run() }
        case .undetermined:
            report(.askingForMicrophone)
            AVAudioApplication.requestRecordPermission { isAllowed in
                if !isAllowed { report(.microphoneOff) }
                _exit(0)
            }
            RunLoop.main.run()
        default:
            end(.microphoneOff)
        }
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
