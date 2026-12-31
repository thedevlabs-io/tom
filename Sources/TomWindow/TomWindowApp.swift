import SwiftUI
import TomCore

/// Runs the window until the user closes it.
public func runWindow() {
    Theme.registerFonts()
    TomWindowApp.main()
}

struct TomWindowApp: App {
    @NSApplicationDelegateAdaptor(WindowDelegate.self) private var delegate
    @StateObject private var window = WindowModel.shared

    var body: some Scene {
        Window("Tom", id: "main") {
            RootView(window: window, meetings: window.meetings, options: window.options, models: window.models)
                .frame(minWidth: 780, minHeight: 540)
        }
        .windowStyle(.hiddenTitleBar)
        .defaultSize(width: 960, height: 660)
    }
}

final class WindowDelegate: NSObject, NSApplicationDelegate {
    func applicationWillFinishLaunching(_ notification: Notification) {
        WindowModel.shared.options.useAppearance()
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        // The menu bar app has no Dock icon. The window has one for as long as it is open.
        NSApp.setActivationPolicy(.regular)
        NSApp.activate()
    }

    /// Closing the window ends the process, which gives all its memory back.
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        for edit in [WindowModel.shared.dictations.edit, WindowModel.shared.meetings.edit] { edit.finish() }
        guard WindowModel.shared.models.isBusy else { return .terminateNow }
        let alert = NSAlert()
        alert.messageText = "A model is still downloading"
        alert.informativeText = "If you close Tom’s window now, the download stops."
        alert.addButton(withTitle: "Keep Downloading")
        alert.addButton(withTitle: "Stop and Close")
        return alert.runModal() == .alertFirstButtonReturn ? .terminateCancel : .terminateNow
    }
}
