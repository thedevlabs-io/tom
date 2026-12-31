import SwiftUI
import TomCore

struct MeetingsPane: View {
    @ObservedObject var model: MeetingsModel

    var body: some View {
        if let meeting = model.open {
            MeetingView(model: model, meeting: meeting)
        } else {
            Page {
                PageTitle(text: "Meetings")
                Spacer()
            } content: {
                RecordCard(model: model)
                if let problem = model.problem { ProblemLabel(text: problem).padding(.top, 14) }
                if !model.unreadable.isEmpty {
                    HStack {
                        ProblemLabel(text: "\(model.unreadable.count) damaged. Tom can’t open it, but didn’t delete it.")
                        Button("Show in Finder") { NSWorkspace.shared.activateFileViewerSelecting(model.unreadable) }.buttonStyle(QuietButton())
                    }
                    .padding(.top, 14)
                }
                if model.meetings.isEmpty {
                    EmptyNote(icon: "person.2", title: "No meetings yet", text: "Start recording when your call begins. It works with Teams, Google Meet, Zoom and any other app.") {}
                } else {
                    SectionTitle(text: "Recorded")
                    LazyVStack(spacing: 8) {
                        ForEach(model.meetings) { meeting in
                            MeetingCard(meeting: meeting, isRecording: meeting.id == model.recordingID) { model.open = meeting }
                        }
                    }
                }
            }
        }
    }
}

private struct RecordCard: View {
    @ObservedObject var model: MeetingsModel
    @Environment(\.accent) private var accent

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            HStack(spacing: 14) {
                Button(action: model.startOrStop) {
                    HStack(spacing: 9) {
                        if model.isRecording {
                            RoundedRectangle(cornerRadius: 2.5).frame(width: 10, height: 10)
                        } else {
                            Circle().fill(accent.fill).frame(width: 10, height: 10)
                        }
                        Text(model.isRecording ? "Stop Recording" : "Record Meeting")
                    }
                }
                .buttonStyle(FilledButton())
                if model.isRecording {
                    Text("Recording. The text appears as people speak.").font(Theme.sans(13.5)).foregroundStyle(accent.text)
                } else {
                    Choice(selection: $model.language, options: Language.allCases.map { ($0, $0.name) })
                }
                Spacer()
            }
            Text("Tom writes down your microphone and everything your Mac plays. It keeps the text, not the sound. Tell the others that you’re recording: in some places the law requires it.")
                .font(Theme.sans(12.5)).foregroundStyle(Theme.muted).lineSpacing(3)
        }
        .card(padding: 20)
    }
}

private struct MeetingCard: View {
    let meeting: Meeting
    let isRecording: Bool
    let open: () -> Void
    @Environment(\.accent) private var accent
    @StateObject private var isHovered = Local(false)

    var body: some View {
        Button(action: open) {
            HStack(spacing: 12) {
                VStack(alignment: .leading, spacing: 5) {
                    Text(meeting.title).font(Theme.sans(14.5, .medium)).foregroundStyle(Theme.text)
                    HStack(spacing: 9) {
                        Text("\(DayName.of(meeting.start)), \(meeting.start.formatted(date: .omitted, time: .shortened))")
                            .font(Theme.mono(11.5)).foregroundStyle(Theme.muted)
                        Tag(text: meeting.language.name)
                    }
                }
                Spacer()
                if isRecording {
                    HStack(spacing: 7) {
                        Circle().fill(accent.fill).frame(width: 7, height: 7)
                        Text("Recording").font(Theme.sans(12.5, .medium)).foregroundStyle(accent.text)
                    }
                }
                Image(systemName: "arrow.right").font(.system(size: 12, weight: .medium)).foregroundStyle(Theme.muted)
                    .offset(x: isHovered.value ? 2 : 0)
            }
            .contentShape(.rect)
            .card()
        }
        .buttonStyle(.plain)
        .onHover { isHovered.value = $0 }
        .animation(.easeOut(duration: 0.12), value: isHovered.value)
    }
}
