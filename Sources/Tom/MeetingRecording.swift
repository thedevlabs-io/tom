import AppKit
import CoreAudio
import TomCore
import TomWindow

/// One meeting: the microphone and everything the Mac plays, written down while it goes on. The sound isn't kept.
final class MeetingRecording: NSObject, NSApplicationDelegate {
    private static let checkInterval = 5.0
    private static let longestWaitForOthers = 20.0
    private static let longestSilence = 600.0

    private let language: Language
    private let store = MeetingStore.standard
    private let meeting: Meeting
    private let microphone = Microphone(preferring: Settings().microphone)
    private var systemSound = SystemSound()
    private lazy var badge = MeetingBadge { [unowned self] in finish(endingWith: .meetingSaved) }
    private let start = ContinuousClock.now
    private var callWatcher = CallWatcher()
    private var hasHeardMicrophone = false
    private var hasLostMicrophone = false
    private var hasWarnedAboutMicrophone = false
    private var othersPlayingFor = 0.0
    private var lastWords = 0.0
    private var isFinishing = false
    private let activity = ProcessInfo.processInfo.beginActivity(options: .userInitiated, reason: "Recording a meeting")

    private let recognition = DispatchQueue(label: "recognition", qos: .utility)
    // Used on the recognition queue only.
    private var tracks: [Speaker: MeetingTrack] = [:]
    private var hasLines = false

    private init(_ language: Language) {
        self.language = language
        meeting = Meeting(title: CallActivity.callAppName.map { "\($0) call" } ?? "Meeting", language: language)
        super.init()
    }

    static func run(_ language: Language) {
        Helper.runWithMicrophone(startsAfterAsking: true) {
            let recording = MeetingRecording(language)
            do { try recording.begin() } catch { Helper.end(.problem(error.localizedDescription)) }
            NSApplication.shared.delegate = recording
            return recording
        }
        // The badge needs an app around it, but no Dock icon.
        NSApplication.shared.setActivationPolicy(.accessory)
        NSApplication.shared.run()
    }

    private func begin() throws {
        microphone.onSound = { [unowned self] in
            hasHeardMicrophone = true
            add($0, from: .you)
        }
        microphone.onDisconnect = { [unowned self] in hasLostMicrophone = true }
        try microphone.start()
        try store.save(meeting)
        store.markAsRecording(meeting.id)
        attempt { [self] in
            guard let model = Settings().usableModel(for: language) else { throw Failure("Download a model for \(language.name) in Tom first.") }
            let recogniser = try Recogniser(model, vocabulary: (try? VocabularyStore.standard.load()) ?? Vocabulary())
            for speaker in Speaker.allCases { tracks[speaker] = MeetingTrack(speaker: speaker, hear: recogniser.words) }
        }
        recordSystemSound()
        watchOutputDevice()
        Timer.scheduledTimer(withTimeInterval: Self.checkInterval, repeats: true) { [unowned self] _ in check() }
        Helper.whenAskedToStop { self.finish(endingWith: .meetingSaved) }
        badge.show()
        Helper.report(.listening)
    }

    /// When the user logs out, macOS waits until the last words are saved.
    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        finish(endingWith: .meetingSaved)
        return .terminateLater
    }

    private func add(_ sound: [Float], from speaker: Speaker) {
        badge.hear(sound)
        let time = secondsSinceStart - Double(sound.count) / Double(PieceCutter.sampleRate)
        attempt { [self] in try save(try tracks[speaker]?.add(sound, at: time) ?? []) }
    }

    private func finish(endingWith event: HelperEvent) {
        guard !isFinishing else { return }
        isFinishing = true
        microphone.stop()
        systemSound.stop()
        badge.showSaving()
        // Sound that arrived just before the stop is still queued ahead of this.
        DispatchQueue.main.async { [self] in
            attempt { [self] in
                for speaker in Speaker.allCases { try save(try tracks[speaker]?.finish() ?? []) }
                if hasLines { Helper.end(event) }
                try store.delete(meeting.id)
                Helper.end(.nothingHeard)
            }
        }
    }

    /// Called on the recognition queue.
    private func save(_ lines: [MeetingLine]) throws {
        guard !lines.isEmpty else { return }
        try store.add(lines, to: meeting.id)
        hasLines = true
        Helper.report(.meetingChanged)
        DispatchQueue.main.async { [self] in lastWords = secondsSinceStart }
    }

    /// Lines that were already saved stay, whatever goes wrong.
    private func attempt(_ work: @escaping () throws -> Void) {
        recognition.async { [self] in
            do { try work() } catch {
                if !hasLines { try? store.delete(meeting.id) }
                Helper.end(.problem(error.localizedDescription))
            }
        }
    }

    private var secondsSinceStart: Double {
        (ContinuousClock.now - start) / .seconds(1)
    }

    // MARK: - Changes during the meeting

    private func check() {
        let activities = CallActivity.now
        if callWatcher.hasCallEnded(activities, at: secondsSinceStart) { return finish(endingWith: .callEnded) }
        if secondsSinceStart - lastWords > Self.longestSilence { return finish(endingWith: .meetingWentQuiet) }
        checkMicrophone()
        if !systemSound.hasHeardSound, activities.contains(where: \.playsSound) { waitForOthers() }
    }

    private func checkMicrophone() {
        if hasLostMicrophone || microphone.shouldReturnToPreferred {
            do {
                try microphone.start()
                (hasLostMicrophone, hasWarnedAboutMicrophone) = (false, false)
                Helper.report(.warning("Tom now hears you through “\(microphone.name)”."))
            } catch {
                hasLostMicrophone = true
                if !hasWarnedAboutMicrophone { Helper.report(.warning("Tom can’t hear you any more. It keeps trying to find a microphone.")) }
                hasWarnedAboutMicrophone = true
            }
        } else if !hasHeardMicrophone, secondsSinceStart < 2 * Self.checkInterval {
            Helper.report(.warning("“\(microphone.name)” isn’t sending any sound."))
        }
    }

    /// macOS only lets sound through to a recording that started after the user allowed it, so Tom keeps starting again.
    private func waitForOthers() {
        othersPlayingFor += Self.checkInterval
        if othersPlayingFor == Self.longestWaitForOthers { Helper.report(.othersNotHeard) }
        restartSystemSound()
    }

    private func recordSystemSound() {
        systemSound.onSound = { [unowned self] in add($0, from: .others) }
        systemSound.onFormatChange = { [unowned self] in restartSystemSound() }
        systemSound.start { Helper.report(.warning($0.localizedDescription)) }
    }

    private func restartSystemSound() {
        guard !isFinishing else { return }
        let hasHeardSound = systemSound.hasHeardSound
        systemSound.stop()
        systemSound = SystemSound(hasHeardSound: hasHeardSound)
        recordSystemSound()
    }

    /// Headphones that connect or disconnect change where the Mac plays, and the recording would go silent.
    private func watchOutputDevice() {
        var address = AudioObjectID.address(kAudioHardwarePropertyDefaultOutputDevice)
        AudioObjectAddPropertyListenerBlock(.system, &address, .main) { [unowned self] _, _ in restartSystemSound() }
    }
}
