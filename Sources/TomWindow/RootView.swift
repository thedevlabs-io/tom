import SwiftUI
import TomCore

struct RootView: View {
    @ObservedObject var window: WindowModel
    @ObservedObject var dictations: DictationsModel
    @ObservedObject var meetings: MeetingsModel
    @ObservedObject var options: OptionsModel

    var body: some View {
        NavigationSplitView {
            List(Pane.allCases, selection: $window.pane) { pane in
                Label(pane.rawValue, systemImage: pane.icon)
                    .badge(pane == .meetings && meetings.isRecording ? Text("Recording") : nil)
            }
            .navigationSplitViewColumnWidth(min: 170, ideal: 180, max: 220)
        } detail: {
            switch window.pane ?? .dictations {
            case .dictations: DictationsPane(model: dictations, options: options)
            case .meetings: MeetingsPane(model: meetings)
            case .shortcuts: ShortcutsPane(model: options)
            case .settings: SettingsPane(model: options)
            }
        }
    }
}

/// A problem that the user should know about, shown where it happened.
struct ProblemLabel: View {
    let text: String

    var body: some View {
        Label(text, systemImage: "exclamationmark.triangle.fill")
            .symbolRenderingMode(.multicolor)
            .font(.callout)
    }
}
