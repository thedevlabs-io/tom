import SwiftUI
import TomCore

struct VocabularyPane: View {
    @ObservedObject var model: VocabularyModel

    var body: some View {
        Page {
            PageTitle(text: "Vocabulary")
            Spacer()
        } content: {
            form
            if let problem = model.problem { ProblemLabel(text: problem).padding(.top, 14) }
            if model.vocabulary.words.isEmpty {
                EmptyNote(icon: "character.book.closed", title: "No words yet", text: "Add the names and words that Tom gets wrong. You can also correct a dictation or a meeting, and Tom often offers to remember the word.") {}
            } else {
                SectionTitle(text: "Your words")
                SettingGroup { ForEach(model.vocabulary.words, content: row) }
            }
        }
    }

    private var form: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack(alignment: .bottom, spacing: 10) {
                field("Word or name", prompt: "Postbox", text: $model.text)
                field("Mistakes", prompt: "post box, post bugs", text: $model.mistakes)
                Button(model.changing == nil ? "Add" : "Save", action: model.submit)
                    .buttonStyle(FilledButton()).disabled(!model.canSubmit).opacity(model.canSubmit ? 1 : 0.4)
                if model.changing != nil { Button("Cancel", action: model.clearForm).buttonStyle(QuietButton()) }
            }
            Text("Tom writes the word in place of its mistakes. Separate several mistakes with commas. For English, every model but Cohere also listens for your words, so you can leave the mistakes empty. TinyASR listens for the 32 newest, Whisper for about the 60 newest.")
                .font(Theme.sans(12.5)).foregroundStyle(Theme.muted).lineSpacing(3)
        }
        .onSubmit(model.submit)
        .card(padding: 18)
    }

    private func field(_ name: String, prompt: String, text: Binding<String>) -> some View {
        VStack(alignment: .leading, spacing: 7) {
            Text(name).font(Theme.sans(12.5, .medium)).foregroundStyle(Theme.muted)
            InputField(prompt: prompt, text: text).accessibilityLabel(name)
        }
    }

    private func row(_ word: VocabularyWord) -> some View {
        SettingRow(title: word.text, detail: word.mistakes.isEmpty ? nil : "Instead of " + word.mistakes.joined(separator: ", ")) {
            HStack(spacing: 2) {
                IconButton(name: "Change", icon: "pencil") { model.beginChanging(word) }
                IconButton(name: "Delete", icon: "trash") { model.delete(word) }
            }
        }
    }
}
