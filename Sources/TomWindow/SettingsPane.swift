import SwiftUI
import TomCore

struct SettingsPane: View {
    @ObservedObject var model: OptionsModel

    var body: some View {
        Form {
            Section("Microphone") {
                Picker("Record with", selection: $model.microphone) {
                    Text("The one macOS uses").tag(String?.none)
                    ForEach(model.microphones) { Text($0.name).tag(Optional($0.id)) }
                    if let missing = missingMicrophone { Text("Not connected").tag(Optional(missing)) }
                }
                if model.microphoneAccess != .granted { microphoneAccess }
            }
            Section("Dictations") {
                Picker("Keep dictations", selection: $model.historyLength) {
                    ForEach(HistoryLength.allCases, id: \.self) { Text($0.name) }
                }
                pasting
            }
            Section {
                Toggle("Open TOM at login", isOn: $model.opensAtLogin)
                if let problem = model.loginProblem { ProblemLabel(text: problem) }
            } footer: {
                Text("Everything stays on this Mac, in \(Storage.folder.path.replacing(NSHomeDirectory(), with: "~")). TOM \(version).")
                    .foregroundStyle(.secondary)
                    .textSelection(.enabled)
            }
        }
        .formStyle(.grouped)
        .navigationTitle("Settings")
    }

    private var missingMicrophone: String? {
        model.microphone.flatMap { chosen in model.microphones.contains { $0.id == chosen } ? nil : chosen }
    }

    @ViewBuilder private var microphoneAccess: some View {
        if model.microphoneAccess == .undetermined {
            Button("Allow the Microphone…") { model.askForMicrophone() }
        } else {
            LabeledContent("TOM isn’t allowed to use the microphone.") {
                Button("Open Settings…") { PrivacySettings.open(.microphone) }
            }
        }
    }

    @ViewBuilder private var pasting: some View {
        if model.canPaste {
            LabeledContent("Pasting", value: "TOM pastes for you")
        } else {
            VStack(alignment: .leading, spacing: 4) {
                LabeledContent("Pasting", value: "You press ⌘V")
                Text("TOM can press ⌘V for you. macOS then lets it control your whole Mac, so only turn this on if you’re comfortable with that.")
                    .font(.caption)
                    .foregroundStyle(.secondary)
                Button("Let TOM Paste for You…") { model.askToPaste() }
            }
        }
    }

    private var version: String {
        Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? ""
    }
}
