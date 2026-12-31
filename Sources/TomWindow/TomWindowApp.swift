import SwiftUI
import TomCore

/// Runs the window until the user closes it.
public func runWindow() {
    TomWindowApp.main()
}

struct TomWindowApp: App {
    @NSApplicationDelegateAdaptor(WindowDelegate.self) private var delegate
    @StateObject private var window = WindowModel(
        dictations: DictationsModel(), meetings: MeetingsModel(), options: OptionsModel()
    )

    var body: some Scene {
        Window("TOM", id: "main") {
            RootView(window: window, dictations: window.dictations, meetings: window.meetings, options: window.options)
                .frame(minWidth: 640, minHeight: 420)
        }
        .defaultSize(width: 820, height: 560)
    }
}

final class WindowDelegate: NSObject, NSApplicationDelegate {
    func applicationDidFinishLaunching(_ notification: Notification) {
        // The menu bar app has no Dock icon. The window has one for as long as it is open.
        NSApp.setActivationPolicy(.regular)
        NSApp.activate()
    }

    /// Closing the window ends the process, which gives all its memory back.
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }
}
