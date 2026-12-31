import CoreAudio
import Foundation
import TomCore

/// One meeting: the microphone and everything the Mac plays, written down while it goes on. The sound isn't kept.
final class MeetingRecording {
    private static let checkInterval = 5.0
    private static let longestWaitForOthers = 20.0

    private let language: Language
    private let store = MeetingStore.standard
    private let meeting: Meeting
    private let microphone: Microphone
    private var systemSound = SystemSound()
    private let start = ContinuousClock.now
    private var callWatcher = CallWatcher()
    private var othersPlayingFor = 0.0
    private var hasLostMicrophone = false
    private var isFinishing = false
    private let activity = ProcessInfo.processInfo.beginActivity(options: .userInitiated, reason: "Recording a meeting")

    private let recognition = DispatchQueue(label: "recognition", qos: .utility)
    // Used on the recognition queue only.
    private var tracks: [Speaker: MeetingTrack] = [:]
    private var hasLines = false

    private init(_ language: Language) {
        self.language = language
        meeting = Meeting(title: CallActivity.callAppName.map { "\($0) call" } ?? "Meeting", language: language)
        microphone = Microphone(preferring: Settings().microphone)
    }

    static func run(_ language: Language) {
        Helper.runWithMicrophone {
            let recording = MeetingRecording(language)
            do { try recording.begin() } catch { Helper.end(.problem(error.localizedDescription)) }
            return recording
        }
    }

    private func begin() throws {
        microphone.onSound = { [unowned self] in add($0, from: .you) }
        microphone.onDisconnect = { [unowned self] in
            hasLostMicrophone = true
            Helper.report(.warning("The microphone was disconnected. TOM uses it again once it is back."))
        }
        try microphone.start()
        try store.save(meeting)
        store.markAsRecording(meeting.id)
        attempt { [self] in
            let recogniser = try Recogniser(language)
            for speaker in [Speaker.you, .others] { tracks[speaker] = MeetingTrack(speaker: speaker, hear: recogniser.words) }
        }
        recordSystemSound()
        watchOutputDevice()
        Timer.scheduledTimer(withTimeInterval: Self.checkInterval, repeats: true) { [unowned self] _ in check() }
        Helper.whenAskedToStop { self.finish(endingWith: .meetingSaved) }
        Helper.report(.listening)
    }

    private func add(_ sound: [Float], from speaker: Speaker) {
        let time = secondsSinceStart - Double(sound.count) / Double(PieceCutter.sampleRate)
        attempt { [self] in save(try tracks[speaker]?.add(sound, at: time) ?? []) }
    }

    private func finish(endingWith event: HelperEvent) {
        guard !isFinishing else { return }
        isFinishing = true
        microphone.stop()
        systemSound.stop()
        // Sound that arrived just before the stop is still queued ahead of this.
        DispatchQueue.main.async { [self] in
            attempt { [self] in
                for speaker in [Speaker.you, .others] { save(try tracks[speaker]?.finish() ?? []) }
                if hasLines { Helper.end(event) }
                try store.delete(meeting.id)
                Helper.end(.nothingHeard)
            }
        }
    }

    private func save(_ lines: [MeetingLine]) {
        guard !lines.isEmpty else { return }
        hasLines = true
        attempt { [self] in
            try store.add(lines, to: meeting.id)
            Helper.report(.meetingChanged)
        }
    }

    /// Lines that were already saved stay, whatever goes wrong.
    private func attempt(_ work: @escaping () throws -> Void) {
        recognition.async {
            do { try work() } catch { Helper.end(.problem(error.localizedDescription)) }
        }
    }

    private var secondsSinceStart: Double {
        (ContinuousClock.now - start) / .seconds(1)
    }

    // MARK: - Changes during the meeting

    private func check() {
        let activities = CallActivity.now
        if callWatcher.hasCallEnded(activities, at: secondsSinceStart) { return finish(endingWith: .callEnded) }
        // The user already knows, so a failed attempt says nothing.
        if hasLostMicrophone, (try? microphone.start()) != nil { hasLostMicrophone = false }

        guard !systemSound.hasHeardSound, activities.contains(where: \.playsSound) else { return }
        othersPlayingFor += Self.checkInterval
        guard othersPlayingFor.truncatingRemainder(dividingBy: Self.longestWaitForOthers) == 0 else { return }
        if othersPlayingFor == Self.longestWaitForOthers { Helper.report(.othersNotHeard) }
        // macOS only lets sound through to a recording that started after the user allowed it.
        restartSystemSound()
    }

    private func recordSystemSound() {
        systemSound.onSound = { [unowned self] in add($0, from: .others) }
        systemSound.start { Helper.report(.warning($0.localizedDescription)) }
    }

    private func restartSystemSound() {
        systemSound.stop()
        systemSound = SystemSound()
        recordSystemSound()
    }

    /// Headphones that connect or disconnect change where the Mac plays, and the recording would go silent.
    private func watchOutputDevice() {
        var address = AudioObjectID.address(kAudioHardwarePropertyDefaultOutputDevice)
        AudioObjectAddPropertyListenerBlock(.system, &address, .main) { [unowned self] _, _ in
            if !isFinishing { restartSystemSound() }
        }
    }
}
