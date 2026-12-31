import AppKit
import CoreAudio
import TomCore

/// Which other apps use the microphone or play sound right now.
enum CallActivity {
    static var now: [CallWatcher.Activity] {
        AudioObjectID.system.objects(kAudioHardwarePropertyProcessObjectList).compactMap { app in
            guard let id = app.value(kAudioProcessPropertyPID, or: pid_t(0)), id != getpid() else { return nil }
            return CallWatcher.Activity(
                app: id,
                usesMicrophone: app.value(kAudioProcessPropertyIsRunningInput, or: UInt32(0)) == 1,
                playsSound: app.value(kAudioProcessPropertyIsRunningOutput, or: UInt32(0)) == 1
            )
        }
    }

    /// The app that is probably in a call. Browsers use the microphone from a helper, whose identifier starts with theirs.
    static var callAppName: String? {
        let identifiers = AudioObjectID.system.objects(kAudioHardwarePropertyProcessObjectList)
            .filter { $0.value(kAudioProcessPropertyIsRunningInput, or: UInt32(0)) == 1 }
            .compactMap { $0.text(kAudioProcessPropertyBundleID) }
        return NSWorkspace.shared.runningApplications.first { app in
            guard app.activationPolicy == .regular, let identifier = app.bundleIdentifier,
                  identifier != Bundle.main.bundleIdentifier
            else { return false }
            return identifiers.contains { $0 == identifier || $0.hasPrefix(identifier + ".") }
        }?.localizedName
    }
}
