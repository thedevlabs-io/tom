import SwiftUI
import TomCore

struct MeetingView: View {
    @ObservedObject var model: MeetingsModel
    let meeting: Meeting

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 14) {
                heading
                if let problem = model.problem { ProblemLabel(text: problem) }
                ForEach(model.paragraphs) { ParagraphRow(paragraph: $0) }
                if model.paragraphs.isEmpty {
                    Text(isRecording ? "The first words appear after about 10 seconds." : "Nobody spoke in this meeting.")
                        .foregroundStyle(.secondary)
                }
            }
            .padding(20)
            .frame(maxWidth: 720, alignment: .leading)
            .frame(maxWidth: .infinity)
        }
        // Follows the newest words while the meeting goes on.
        .defaultScrollAnchor(isRecording ? .bottom : .top, for: .initialOffset)
        .defaultScrollAnchor(isRecording ? .bottom : .top, for: .sizeChanges)
        .navigationTitle(meeting.title)
        .toolbar { buttons }
        .confirmationDialog("Delete this meeting?", isPresented: $model.isConfirmingDelete) {
            Button("Delete", role: .destructive) { model.deleteOpen() }
        } message: {
            Text("You can’t get it back.")
        }
    }

    private var isRecording: Bool { model.recordingID == meeting.id }

    private var heading: some View {
        VStack(alignment: .leading, spacing: 4) {
            TextField("Title", text: Binding(get: { meeting.title }, set: model.rename))
                .textFieldStyle(.plain)
                .font(.title2.bold())
            Text("\(meeting.start.formatted(date: .long, time: .shortened)) · \(meeting.language.name)")
                .foregroundStyle(.secondary)
        }
    }

    @ToolbarContentBuilder private var buttons: some ToolbarContent {
        ToolbarItem(placement: .navigation) {
            Button("All Meetings", systemImage: "chevron.left") { model.open = nil }
        }
        ToolbarItemGroup {
            if isRecording { Button("Stop Recording", systemImage: "stop.fill") { model.startOrStop() }.tint(.red) }
            Button("Copy", systemImage: "doc.on.doc") { model.copyOpen() }.disabled(model.paragraphs.isEmpty)
            Button("Save as File…", systemImage: "square.and.arrow.down") { model.saveOpenAsFile() }
                .disabled(model.paragraphs.isEmpty)
            Button("Delete…", systemImage: "trash") { model.isConfirmingDelete = true }.disabled(isRecording)
        }
    }
}

private struct ParagraphRow: View {
    let paragraph: MeetingParagraph

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 14) {
            VStack(alignment: .leading, spacing: 2) {
                Text(paragraph.speaker.name)
                    .font(.callout.weight(.semibold))
                    .foregroundStyle(paragraph.speaker == .you ? AnyShapeStyle(.tint) : AnyShapeStyle(.primary))
                Text(paragraph.time).font(.caption.monospacedDigit()).foregroundStyle(.secondary)
            }
            .frame(width: 58, alignment: .leading)
            Text(paragraph.text).textSelection(.enabled).lineSpacing(2)
        }
    }
}
