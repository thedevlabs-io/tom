import AppKit

public enum Clipboard {
    public static func copy(_ text: String) {
        // Otherwise macOS would offer the text to the user's iPhone and other Macs.
        NSPasteboard.general.prepareForNewContents(with: .currentHostOnly)
        NSPasteboard.general.setString(text, forType: .string)
    }
}
