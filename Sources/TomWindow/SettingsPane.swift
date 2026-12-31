import ServiceManagement
import SwiftUI
import TomCore

struct SettingsPane: View {
    @ObservedObject var model: OptionsModel
    @ObservedObject var languages: LanguagesModel

    var body: some View {
        Page {
            PageTitle(text: "Settings")
            Spacer()
        } content: {
            Text("Languages").font(Theme.sans(13, .medium)).foregroundStyle(Theme.muted).padding(.bottom, 10)
            SettingGroup { ForEach(Language.allCases, id: \.self) { LanguageRow(model: languages, language: $0) } }
            SectionTitle(text: "Dictation")
            SettingGroup {
                SettingRow(title: "Microphone", detail: nil) { Dropdown(selection: $model.microphone, options: microphones) }
                if model.microphoneAccess != .granted { microphoneAccess }
                pasting
                SettingRow(title: "Keep dictations", detail: "Only the text, never the sound.", problem: model.historyProblem) {
                    Dropdown(selection: $model.historyLength, options: HistoryLength.allCases.map { ($0, $0.name) })
                }
            }
            SectionTitle(text: "While Tom records")
            SettingGroup {
                SettingRow(title: "Recording badge", detail: "It floats above your windows while you dictate or record a meeting. Click where you want it.") {
                    PositionPicker(selection: $model.badgePosition)
                }
                SettingRow(title: "Show the time", detail: "How long a meeting has been recorded.") {
                    Toggle("Show the time", isOn: $model.badgeShowsTime).labelsHidden().toggleStyle(.switch)
                }
                SettingRow(title: "Show a stop button", detail: "To stop a meeting from the badge.") {
                    Toggle("Show a stop button", isOn: $model.badgeShowsStopButton).labelsHidden().toggleStyle(.switch)
                }
            }
            SectionTitle(text: "General")
            SettingGroup {
                SettingRow(title: "Theme") {
                    Choice(selection: $model.appearance, options: Appearance.allCases.map { ($0, $0.name) })
                }
                SettingRow(title: "Colour", detail: "Marks whatever is active.") {
                    ColorChoice(selection: $model.accentColor)
                }
                SettingRow(title: "Open Tom at login", problem: model.loginProblem) {
                    if model.loginProblem != nil {
                        Button("Open Login Items") { SMAppService.openSystemSettingsLoginItems() }.buttonStyle(QuietButton())
                    }
                    Toggle("Open Tom at login", isOn: $model.opensAtLogin).labelsHidden().toggleStyle(.switch)
                }
            }
            Text("Tom \(version) · Everything stays on this Mac")
                .font(Theme.sans(12.5)).foregroundStyle(Theme.muted)
                .frame(maxWidth: .infinity).padding(.top, 20)
        }
        .confirmationDialog(
            "Delete \(model.pendingHistory?.count ?? 0) older dictations?",
            isPresented: Binding(get: { model.pendingHistory != nil }, set: { if !$0 { model.pendingHistory = nil } })
        ) {
            Button("Delete", role: .destructive) { model.confirmPendingHistory() }
        } message: {
            Text("They are older than you want to keep. You can’t get them back.")
        }
    }

    private var microphones: [(value: String?, name: String)] {
        let connected = model.microphones.map { (value: Optional($0.id), name: $0.name) }
        let isMissing = model.microphone != nil && !connected.contains { $0.value == model.microphone }
        return [(nil, "The one macOS uses")] + connected + (isMissing ? [(model.microphone, "Not connected")] : [])
    }

    private var microphoneAccess: some View {
        SettingRow(title: "Microphone access", detail: "Tom can’t hear you yet.") {
            if model.microphoneAccess == .undetermined {
                Button("Allow") { model.askForMicrophone() }.buttonStyle(FilledButton())
            } else {
                Button("Open System Settings") { PrivacySettings.open(.microphone) }.buttonStyle(QuietButton())
            }
        }
    }

    @ViewBuilder private var pasting: some View {
        if model.canPaste {
            SettingRow(title: "Paste for me", detail: "Tom puts the text where your cursor is.") {
                Label("On", systemImage: "checkmark").font(Theme.sans(13, .medium)).foregroundStyle(Theme.muted)
            }
        } else {
            SettingRow(title: "Paste for me", detail: model.isWaitingToPaste ? Self.waitingToPaste : "Now you press ⌘V. If Tom does it, macOS lets it control your whole Mac, so only turn this on if you’re comfortable with that.") {
                Button(model.isWaitingToPaste ? "Open System Settings" : "Turn On") { model.askToPaste() }.buttonStyle(QuietButton())
            }
        }
    }

    private static let waitingToPaste = "macOS doesn’t allow it yet. If Tom is already on in the list, it belongs to an older version: remove it with − and add Tom again."

    private var version: String {
        Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? ""
    }
}
