import SwiftUI
import TomCore

struct ShortcutsPane: View {
    @ObservedObject var model: OptionsModel

    var body: some View {
        Form {
            Section {
                ForEach(ShortcutAction.allCases, id: \.self, content: row)
            } footer: {
                Text("They work in every app. Click one, then press the new keys. Press Escape to keep the old ones.")
                    .foregroundStyle(.secondary)
            }
            Section {
                Picker("Dictation shortcuts", selection: $model.holdsToTalk) {
                    Text("Hold while you speak").tag(true)
                    Text("Press to start, press again to stop").tag(false)
                }
                .pickerStyle(.inline)
            }
            Button("Use Default Shortcuts") { model.useDefaultShortcuts() }.disabled(model.usesDefaultShortcuts)
        }
        .formStyle(.grouped)
        .navigationTitle("Shortcuts")
        .onDisappear { model.stopPicking() }
    }

    private func row(_ action: ShortcutAction) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            LabeledContent(action.name) {
                Button { model.picking == action ? model.stopPicking() : model.pickShortcut(for: action) } label: {
                    Text(model.picking == action ? "Press the keys…" : model.shortcut(for: action).name)
                        .frame(minWidth: 110)
                }
            }
            if let problem = model.shortcutProblem, problem.action == action { ProblemLabel(text: problem.text) }
        }
    }
}
