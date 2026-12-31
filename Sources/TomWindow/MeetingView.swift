import SwiftUI
import TomCore

/// One meeting, laid out like a chat: the others on the left, you on the right.
struct MeetingView: View {
    @ObservedObject var model: MeetingsModel
    let meeting: Meeting

    var body: some View {
        Page {
            HStack(spacing: 4) {
                IconButton(name: "All meetings", icon: "arrow.left") { model.open = nil }.padding(.leading, -8)
                Spacer()
                if isRecording { Button("Stop Recording") { model.startOrStop() }.buttonStyle(FilledButton()).padding(.trailing, 8) }
                IconButton(name: "Copy", icon: "doc.on.doc") { model.copyOpen() }
                IconButton(name: "Save as a file", icon: "square.and.arrow.down") { model.saveOpenAsFile() }
                if !isRecording { IconButton(name: "Delete", icon: "trash") { model.isConfirmingDelete = true } }
            }
            .padding(.bottom, 16)
            TextField("Title", text: Binding(get: { meeting.title }, set: model.rename))
                .textFieldStyle(.plain).font(Theme.sans(26, .semibold)).kerning(-0.8).foregroundStyle(Theme.text)
            HStack(spacing: 9) {
                Text(meeting.start.formatted(date: .long, time: .shortened)).font(Theme.mono(12)).foregroundStyle(Theme.muted)
                Tag(text: meeting.language.name)
            }
            .padding(.top, 6)
            .padding(.bottom, 26)
            if let problem = model.problem { ProblemLabel(text: problem) }
            if model.paragraphs.isEmpty {
                Text(isRecording ? "The first words appear after about 10 seconds." : "Nobody spoke in this meeting.")
                    .font(Theme.sans(14)).foregroundStyle(Theme.muted)
            }
            LazyVStack(spacing: 14) { ForEach(model.paragraphs) { Bubble(paragraph: $0) } }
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

    private var isRecording: Bool { model.recordingID == meeting.id }
}

private struct Bubble: View {
    let paragraph: MeetingParagraph

    var body: some View {
        VStack(alignment: isYou ? .trailing : .leading, spacing: 6) {
            HStack(spacing: 7) {
                Text(paragraph.speaker.name).font(Theme.sans(12, .medium)).foregroundStyle(isYou ? Theme.accentText : Theme.muted)
                Text(paragraph.time).font(Theme.mono(11)).foregroundStyle(Theme.muted)
            }
            Text(paragraph.text)
                .font(Theme.sans(14.5)).foregroundStyle(Theme.text).lineSpacing(4).textSelection(.enabled)
                .padding(.horizontal, 16).padding(.vertical, 12)
                .background(isYou ? Theme.accentSoft : Theme.card, in: .rect(cornerRadius: 16))
                .overlay { RoundedRectangle(cornerRadius: 16).strokeBorder(isYou ? Theme.accent.opacity(0.35) : Theme.border) }
        }
        .frame(maxWidth: 540, alignment: isYou ? .trailing : .leading)
        .frame(maxWidth: .infinity, alignment: isYou ? .trailing : .leading)
    }

    private var isYou: Bool { paragraph.speaker == .you }
}
