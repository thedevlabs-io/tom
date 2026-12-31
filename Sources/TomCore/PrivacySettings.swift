import AppKit

/// The parts of System Settings where the user allows what Tom needs.
public enum PrivacySettings: String {
    case microphone = "Privacy_Microphone"
    case pressingKeys = "Privacy_Accessibility"
    case systemSound = "Privacy_AudioCapture"

    public static func open(_ section: PrivacySettings) {
        let address = "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?" + section.rawValue
        if let url = URL(string: address) { NSWorkspace.shared.open(url) }
    }
}
