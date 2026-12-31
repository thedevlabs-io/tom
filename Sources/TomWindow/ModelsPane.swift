import SwiftUI
import TomCore

struct ModelsPane: View {
    @ObservedObject var models: ModelsModel

    var body: some View {
        Page {
            PageTitle(text: "Models")
            Spacer()
        } content: {
            Text("A model turns your voice into text. All of them run on this Mac. The bigger ones hear better, but need more space and memory while you speak.")
                .font(Theme.sans(13)).foregroundStyle(Theme.muted).lineSpacing(3)
            ForEach(Language.allCases, id: \.self) { language in
                SectionTitle(text: language.name)
                SettingGroup {
                    ForEach(SpeechModel.of(language)) {
                        ModelRow(models: models, model: $0, title: $0.name, detail: detail(of: $0), suggestion: $0.suggestion)
                    }
                }
            }
            Text("The mistakes come from our own test, with recordings of real speakers in English and Tamil.")
                .font(Theme.sans(12.5)).foregroundStyle(Theme.muted).padding(.top, 14).padding(.horizontal, 4)
        }
    }

    private func detail(of model: SpeechModel) -> String {
        "\(model.mistakes) of 100 words wrong. Needs \(model.memory.formatted()) GB of memory while you speak."
    }
}
