import SwiftUI
import TomCore

struct MeetingsPane: View {
    @ObservedObject var model: MeetingsModel

    var body: some View {
        if let meeting = model.open {
            MeetingView(model: model, meeting: meeting)
        } else {
            VStack(spacing: 0) {
                RecordBar(model: model)
                Divider()
                if let problem = model.problem { ProblemLabel(text: problem).padding() }
                list
            }
            .navigationTitle("Meetings")
        }
    }

    @ViewBuilder private var list: some View {
        if model.meetings.isEmpty {
            ContentUnavailableView(
                "No meetings yet", systemImage: "person.2.wave.2",
                description: Text("Start recording when your call begins. It works with Teams, Google Meet, Zoom and any other app.")
            )
        } else {
            List(model.meetings) { meeting in
                Button { model.open = meeting } label: {
                    MeetingRow(meeting: meeting, isRecording: meeting.id == model.recordingID)
                }
                .buttonStyle(.plain)
            }
        }
    }
}

private struct RecordBar: View {
    @ObservedObject var model: MeetingsModel

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Button(model.isRecording ? "Stop Recording" : "Record Meeting", systemImage: model.isRecording ? "stop.fill" : "record.circle") {
                    model.startOrStop()
                }
                .buttonStyle(.borderedProminent)
                .tint(model.isRecording ? .red : .accentColor)
                Picker("Language", selection: $model.language) {
                    ForEach(Language.allCases, id: \.self) { Text($0.name) }
                }
                .labelsHidden()
                .fixedSize()
                .disabled(model.isRecording)
                Spacer()
            }
            Text("TOM writes down your microphone and everything your Mac plays. It keeps the text, not the sound. Tell the others that you’re recording: in some places the law requires it.")
                .font(.caption)
                .foregroundStyle(.secondary)
        }
        .padding()
    }
}

private struct MeetingRow: View {
    let meeting: Meeting
    let isRecording: Bool

    var body: some View {
        HStack {
            VStack(alignment: .leading, spacing: 3) {
                Text(meeting.title)
                Text("\(DayName.of(meeting.start)), \(meeting.start.formatted(date: .omitted, time: .shortened)) · \(meeting.language.name)")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            Spacer()
            if isRecording { Label("Recording", systemImage: "record.circle").foregroundStyle(.red) }
            Image(systemName: "chevron.right").foregroundStyle(.tertiary)
        }
        .padding(.vertical, 5)
        .contentShape(.rect)
        .alignmentGuide(.listRowSeparatorLeading) { _ in 0 }
    }
}
