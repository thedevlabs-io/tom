import SwiftUI
import TomCore

/// The first steps: get a language, allow the microphone, and try it.
struct WelcomeView: View {
    @ObservedObject var options: OptionsModel
    @ObservedObject var models: ModelsModel

    var body: some View {
        ScrollView {
            VStack(spacing: 0) {
                Drawing(name: "logo", size: 72, color: options.accentColor)
                Text("Say it, and Tom types it").font(Theme.sans(32, .semibold)).kerning(-1.1).foregroundStyle(Theme.text).padding(.top, 22)
                Text("It works in every app. What you say never leaves this Mac.")
                    .font(Theme.sans(15)).foregroundStyle(Theme.muted).padding(.top, 8).padding(.bottom, 30)
                VStack(alignment: .leading, spacing: 0) {
                    step("Choose your languages", isDone: models.hasModel) {
                        SettingGroup { ForEach(Language.allCases, id: \.self, content: row) }
                    }
                    step("Let Tom hear you", isDone: options.microphoneAccess == .allowed) { microphone }
                }
                .frame(maxWidth: 560)
                Button("Start Using Tom") { options.isSetUp = true }
                    .buttonStyle(FilledButton())
                    .disabled(!isReady)
                    .opacity(isReady ? 1 : 0.4)
                    .padding(.top, 30)
                Text(hint).font(Theme.sans(12.5)).foregroundStyle(Theme.muted).padding(.top, 12)
                BuiltBy().padding(.top, 34)
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, 52)
        }
        .scrollIndicators(.never)
    }

    /// The first steps only offer the lightest model of each language. The page with all of them comes later.
    @ViewBuilder private func row(_ language: Language) -> some View {
        if let model = SpeechModel.of(language).first {
            ModelRow(models: models, model: model, title: language.name, detail: language.summary)
        }
    }

    private var isReady: Bool { models.hasModel && options.microphoneAccess == .allowed }

    private var hint: String {
        let english = options.shortcut(for: .dictateEnglish)?.name ?? "", tanglish = options.shortcut(for: .dictateTanglish)?.name ?? ""
        return "Then hold \(english) and speak English, or \(tanglish) for Tanglish. You can change the keys later."
    }

    private var microphone: some View {
        SettingRow(title: "Microphone", detail: "Tom only listens while you hold a key or record a meeting.") {
            switch options.microphoneAccess {
            case .allowed: Label("Allowed", systemImage: "checkmark").font(Theme.sans(13, .medium)).foregroundStyle(Theme.muted)
            case .notAsked: Button("Allow") { options.askForMicrophone() }.buttonStyle(FilledButton())
            case .refused: Button("Open System Settings") { PrivacySettings.open(.microphone) }.buttonStyle(QuietButton())
            }
        }
        .card(padding: 0)
    }

    private func step(_ title: String, isDone: Bool, @ViewBuilder content: () -> some View) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 8) {
                Image(systemName: isDone ? "checkmark.circle.fill" : "circle").foregroundStyle(isDone ? Theme.text : Theme.muted)
                Text(title).font(Theme.sans(14, .medium)).foregroundStyle(Theme.text)
            }
            content()
        }
        .padding(.top, 18)
    }
}
