import SwiftUI
import TomCore

struct ShortcutsPane: View {
    @ObservedObject var model: OptionsModel

    var body: some View {
        Page {
            PageTitle(text: "Shortcuts")
            Spacer()
            if !model.usesDefaultShortcuts { Button("Use Defaults") { model.useDefaultShortcuts() }.buttonStyle(QuietButton()) }
        } content: {
            SettingGroup { ForEach(ShortcutAction.allCases, id: \.self, content: row) }
            Text("They work in every app. Click a key to change it. One key is enough, such as Right ⌥ or fn.")
                .font(Theme.sans(12.5)).foregroundStyle(Theme.muted).padding(.top, 12).padding(.horizontal, 4)
            SectionTitle(text: "When you dictate")
            Choice(selection: $model.holdsToTalk, options: [(true, "Hold while you speak"), (false, "Press to start and to stop")])
        }
        .onDisappear { model.stopPicking() }
    }

    private func row(_ action: ShortcutAction) -> some View {
        let isPicking = model.picking == action
        return SettingRow(
            title: action.name, detail: detail(of: action), problem: model.shortcutProblem?.action == action ? model.shortcutProblem?.text : nil
        ) {
            Button { isPicking ? model.stopPicking() : model.pickShortcut(for: action) } label: {
                Keycap(name: isPicking ? "Press a key…" : model.shortcut(for: action)?.name ?? "Set a key", isActive: isPicking)
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Change the key for “\(action.name)”")
            .accessibilityValue(model.shortcut(for: action)?.name ?? "No key")
        }
    }

    private func detail(of action: ShortcutAction) -> String {
        if let language = action.language, Settings().usableModel(for: language) == nil {
            return "Download a model for \(language.name) first."
        }
        return switch action {
        case .dictateEnglish: "Tom writes what you say in English."
        case .dictateTanglish: "Tom writes Tamil and English in English letters."
        case .recordMeeting: "Starts recording, and stops when you press it again."
        }
    }
}
