import SwiftUI
import TomCore

/// One meeting, laid out like a chat: the others on the left, you on the right.
struct MeetingView: View {
    @ObservedObject var model: MeetingsModel
    let meeting: Meeting

    var body: some View {
        Page {
            Button { if model.edit.leave() { model.open = nil } } label: { PageTitle(text: "Meetings", color: Theme.muted) }
                .buttonStyle(.plain)
                .accessibilityLabel("All meetings")
            Image(systemName: "chevron.right").font(.system(size: 12, weight: .semibold)).foregroundStyle(Theme.muted).accessibilityHidden(true)
            TextField("Title", text: Binding(get: { meeting.title }, set: model.rename))
                .textFieldStyle(.plain).font(Theme.title).kerning(-0.6).foregroundStyle(Theme.text)
            controls
        } content: {
            HStack(spacing: 9) {
                Text(meeting.start.formatted(date: .long, time: .shortened)).font(Theme.mono(12)).foregroundStyle(Theme.muted)
                Tag(text: meeting.language.name)
            }
            .padding(.bottom, 24)
            if let problem = model.problem { ProblemLabel(text: problem) }
            if model.paragraphs.isEmpty {
                Text(isRecording ? "The first words appear after about 10 seconds." : "Nobody spoke in this meeting.")
                    .font(Theme.sans(14)).foregroundStyle(Theme.muted)
            }
            LazyVStack(spacing: 14) { ForEach(model.paragraphs) { Bubble(paragraph: $0, model: model) } }
        }
        // Follows the newest words while the meeting goes on.
        .defaultScrollAnchor(isRecording ? .bottom : .top, for: .initialOffset)
        .defaultScrollAnchor(isRecording ? .bottom : .top, for: .sizeChanges)
        .confirmationDialog("Delete this meeting?", isPresented: $model.isConfirmingDelete) {
            Button("Delete", role: .destructive) { model.deleteOpen() }
        } message: {
            Text("You can’t get it back.")
        }
    }

    private var controls: some View {
        HStack(spacing: 4) {
            if isRecording {
                Button("Stop") { model.startOrStop() }.buttonStyle(FilledButton()).help("Stop recording").padding(.trailing, 6)
            }
            IconButton(name: "Copy", icon: "doc.on.doc") { model.copyOpen() }
            IconButton(name: "Save as a file", icon: "square.and.arrow.down") { model.saveOpenAsFile() }
            if !isRecording { IconButton(name: "Delete", icon: "trash") { model.isConfirmingDelete = true } }
        }
        .fixedSize()
        .padding(.trailing, -8)
    }

    private var isRecording: Bool { model.recordingID == meeting.id }
}

private struct Bubble: View {
    let paragraph: MeetingParagraph
    @ObservedObject var model: MeetingsModel
    @StateObject private var isHovered = Local(false)

    var body: some View {
        VStack(alignment: isYou ? .trailing : .leading, spacing: 6) {
            HStack(spacing: 7) {
                if isYou { pencil }
                Text(paragraph.speaker.name).font(Theme.sans(12, .medium)).foregroundStyle(isYou ? Theme.text : Theme.muted)
                Text(paragraph.time).font(Theme.mono(11)).foregroundStyle(Theme.muted)
                if !isYou { pencil }
            }
            Group {
                if isEdited { EditableText(text: paragraph.text, edit: model.edit) } else { EditableText.plain(paragraph.text) }
            }
                .padding(.horizontal, 16).padding(.vertical, 12)
                .background(isYou ? Theme.raised : Theme.card, in: .rect(cornerRadius: Corner.card))
                .overlay { RoundedRectangle(cornerRadius: Corner.card).strokeBorder(Theme.border) }
            if isEdited { LearnedWords(edit: model.edit) }
        }
        .onHover { isHovered.value = $0 }
        .accessibilityAction(named: "Correct") { model.correct(paragraph) }
        .frame(maxWidth: 540, alignment: isYou ? .trailing : .leading)
        .frame(maxWidth: .infinity, alignment: isYou ? .trailing : .leading)
    }

    private var pencil: some View {
        IconButton(name: "Correct", icon: "pencil") { model.correct(paragraph) }.frame(height: 14).opacity(isHovered.value ? 1 : 0)
    }

    private var isEdited: Bool { model.editedID == paragraph.id }

    private var isYou: Bool { paragraph.speaker == .you }
}
