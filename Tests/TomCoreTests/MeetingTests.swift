import TomCore
import Testing

struct MeetingTests {
    @Test func putsBothSidesInOrder() {
        let paragraphs = MeetingText.paragraphs(from: [
            line(.others, 0, 2, "How are you?"), line(.others, 5, 7, "Good to hear."), line(.others, 7.5, 9, "Let us start."),
            line(.you, 2.5, 4, "I am fine, thanks."),
        ], in: .english)
        #expect(paragraphs.map(\.speaker) == [.others, .you, .others])
        #expect(paragraphs.map(\.text) == ["How are you?", "I am fine, thanks.", "Good to hear. Let us start."])
        #expect(paragraphs.map(\.time) == ["0:00", "0:02", "0:05"])
    }

    @Test func leavesOutWhatTheMicrophoneHeardFromTheSpeakers() {
        let paragraphs = MeetingText.paragraphs(from: [
            line(.others, 10, 13, "The release is ready for review."), line(.you, 10.2, 13.3, "The release ready for a review"),
            line(.you, 14, 15, "Great, I will review it today."), line(.you, 40, 43, "The release is ready for review."),
        ], in: .english)
        #expect(paragraphs.map(\.text) == [
            "The release is ready for review.", "Great, I will review it today.", "The release is ready for review.",
        ])
    }

    @Test func keepsAReplyThatRepeatsTheQuestion() {
        let paragraphs = MeetingText.paragraphs(from: [
            line(.others, 0, 3, "Can we release on Wednesday after the review?"), line(.you, 3.6, 5.5, "Yes, we can release on Wednesday."),
        ], in: .english)
        #expect(paragraphs.map(\.speaker) == [.others, .you])
    }

    @Test func keepsAQuickReply() {
        let paragraphs = MeetingText.paragraphs(from: [line(.others, 0, 2, "Yes or no?"), line(.you, 2.1, 2.6, "No.")], in: .english)
        #expect(paragraphs.map(\.text) == ["Yes or no?", "No."])
    }

    @Test func leavesOutAShortEcho() {
        let paragraphs = MeetingText.paragraphs(from: [
            line(.others, 0, 1, "Okay, thanks."), line(.you, 0.1, 1.1, "Okay thanks."),
            // tinyasr often sets the end of the last word too late.
            line(.others, 49.87, 50.55, "of others."), line(.you, 49.85, 51.05, "of others."),
        ], in: .english)
        #expect(paragraphs.map(\.speaker) == [.others, .others])
    }

    @Test func showsWhatTheUserWroteInstead() throws {
        let lines = [line(.you, 0, 2, "I almost hear."), line(.you, 2.5, 4, "I realise it midweed."), line(.others, 5, 6, "Fine.")]
        let vocabulary = Vocabulary([VocabularyWord("Friday", insteadOf: ["fry day"])])
        let before = MeetingText.paragraphs(from: lines, in: .english)
        let edit = MeetingEdit(before[0], text: "I am almost here. fry day it is.")
        let later = lines + [line(.you, 6.5, 8, "See you fry day.")]
        let after = MeetingText.paragraphs(from: later, edits: [edit], in: .english, vocabulary: vocabulary)
        #expect(after.map(\.text) == ["I am almost here. fry day it is.", "Fine.", "See you Friday."])
        let removed = MeetingText.paragraphs(from: later, edits: [MeetingEdit(before[0], text: "")], in: .english)
        #expect(removed.map(\.text) == ["Fine.", "See you fry day."])
    }

    @Test func writesTamilInEnglishLetters() {
        let paragraphs = MeetingText.paragraphs(from: [line(.you, 0, 1, "நாளைக்கு client call இருக்கு.")], in: .tanglish)
        #expect(paragraphs.map(\.text) == ["Naalaikku client call irukku."])
    }

    @Test func timesSentencesFromTheStartOfTheMeeting() throws {
        var track = MeetingTrack(speaker: .others) { sound in
            sound.isEmpty ? [] : [RecognisedWord("Hello.", start: 0.5, end: 1), RecognisedWord("Bye.", start: 1.5, end: 1.9)]
        }
        let second = [Float](repeating: 0.1, count: 16_000)
        let early = try track.add(second, at: 60) + track.add(second, at: 61)
        // Nothing arrives for a while, so what came before is final.
        let afterGap = try track.add(second, at: 100)
        let atEnd = try track.finish()
        #expect(early.isEmpty)
        #expect(afterGap.map(\.start) == [60.5, 61.5])
        #expect(atEnd.map(\.start) == [100.5, 101.5])
    }

    @Test func noticesWhenTheCallEnds() {
        var watcher = CallWatcher()
        let call = CallWatcher.Activity(app: 1, usesMicrophone: true, playsSound: true)
        let muted = CallWatcher.Activity(app: 1, usesMicrophone: false, playsSound: true)
        let music = CallWatcher.Activity(app: 2, usesMicrophone: false, playsSound: true)
        let inCall = stride(from: 0.0, to: 60, by: 5).map { watcher.hasCallEnded([call, music], at: $0) }
        let whileMuted = stride(from: 60.0, to: 200, by: 5).map { watcher.hasCallEnded([muted, music], at: $0) }
        let afterwards = [200.0, 225, 230].map { watcher.hasCallEnded([music], at: $0) }
        #expect(!(inCall + whileMuted).contains(true))
        #expect(afterwards == [false, false, true])
    }

    @Test func followsACallToAnotherApp() {
        var watcher = CallWatcher()
        let first = CallWatcher.Activity(app: 1, usesMicrophone: true, playsSound: true)
        let second = CallWatcher.Activity(app: 2, usesMicrophone: true, playsSound: true)
        let before = stride(from: 0.0, to: 60, by: 5).map { watcher.hasCallEnded([first], at: $0) }
        let between = stride(from: 60.0, to: 80, by: 5).map { watcher.hasCallEnded([], at: $0) }
        let after = stride(from: 80.0, to: 200, by: 5).map { watcher.hasCallEnded([second], at: $0) }
        #expect(!(before + between + after).contains(true))
    }

    @Test func doesNotTakeADictationForACall() {
        var watcher = CallWatcher()
        let dictation = CallWatcher.Activity(app: 3, usesMicrophone: true, playsSound: true)
        let speaking = stride(from: 0.0, to: 20, by: 5).map { watcher.hasCallEnded([dictation], at: $0) }
        let afterwards = stride(from: 20.0, to: 200, by: 5).map { watcher.hasCallEnded([], at: $0) }
        #expect(!(speaking + afterwards).contains(true))
    }

    private func line(_ speaker: Speaker, _ start: Double, _ end: Double, _ text: String) -> MeetingLine {
        MeetingLine(speaker: speaker, start: start, end: end, text: text)
    }
}
