import AppKit
import TomCore
import TomWindow

/// One dictation, from the microphone to the pasted text. It runs in a process of its own, because tinyasr keeps
/// most of its memory after its models are freed and only exiting gives that back.
final class Dictation: NSObject, NSApplicationDelegate {
    /// People let go of the shortcut while their last word is still sounding.
    private static let extraRecording = 0.15
    private static let longestWaitForSound = 3.0
    /// Enough for a slow Mac that uses a bigger model for the first time. The menu bar app ends this process a little later.
    private static let longestWaitForText = 25.0
    /// The microphone must not stay on if macOS never reports that the shortcut was let go.
    static let longest = 300.0

    private let language: Language
    private let settings = Settings()
    private let microphone: Microphone
    /// Loads its model as soon as the dictation starts.
    private lazy var transcriber = Transcriber(language, model: settings.usableModel(for: language)) { [unowned self] _ in
        // Speaking on would be for nothing. What was recognised until now gets written, with the reason.
        DispatchQueue.main.async { self.finish() }
    }
    // Made when the first sound arrives, so that it doesn't delay the microphone.
    private lazy var badge = DictationBadge()
    private let isBesideMeeting: Bool
    private var isListening = false
    private var isFinishing = false

    private init(_ language: Language, isBesideMeeting: Bool) {
        self.language = language
        self.isBesideMeeting = isBesideMeeting
        microphone = Microphone(preferring: settings.microphone)
        super.init()
    }

    static func run(_ language: Language, isBesideMeeting: Bool) {
        Helper.runWithMicrophone(startsAfterAsking: false) {
            let dictation = Dictation(language, isBesideMeeting: isBesideMeeting)
            dictation.start()
            NSApplication.shared.delegate = dictation
            return dictation
        }
        // The badge needs an app around it, but no Dock icon.
        NSApplication.shared.setActivationPolicy(.accessory)
        NSApplication.shared.run()
    }

    private func start() {
        _ = transcriber
        microphone.onSound = { [unowned self] in hear($0) }
        microphone.onDisconnect = { [unowned self] in
            finish(endingWith: .problem("The microphone was disconnected, so the text may be cut short."))
        }
        do { try microphone.start() } catch { Helper.end(.problem(error.localizedDescription)) }

        DispatchQueue.main.asyncAfter(deadline: .now() + Self.longestWaitForSound) { [unowned self] in
            if !isListening { Helper.end(.problem("The microphone isn’t sending any sound.")) }
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + Self.longest) { [unowned self] in finish() }
        Helper.whenAskedToStop {
            DispatchQueue.main.asyncAfter(deadline: .now() + Self.extraRecording) { self.finish() }
        }
    }

    /// When the user logs out, macOS waits until the text is saved.
    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        finish()
        return .terminateLater
    }

    private func hear(_ sound: [Float]) {
        if !isListening {
            isListening = true
            Helper.report(.listening)
            badge.show(at: settings.badgePosition, isBesideMeeting: isBesideMeeting)
        }
        badge.hear(sound)
        transcriber.add(sound)
    }

    private func finish(endingWith notice: HelperEvent? = nil) {
        guard !isFinishing else { return }
        isFinishing = true
        let app = NSWorkspace.shared.frontmostApplication
        microphone.stop()
        badge.showWriting()
        // Sound that arrived just before the stop is still queued ahead of this.
        DispatchQueue.main.async {
            self.transcriber.finish(within: Self.longestWaitForText) { text, failure in
                let notice = failure.map { .problem($0.localizedDescription) } ?? notice
                guard !text.isEmpty else { Helper.end(notice ?? .nothingHeard) }
                let notSaved = self.save(text)
                Paster.paste(text + " ", into: app).forEach(Helper.report)
                if let problem = notice ?? notSaved { Helper.report(problem) }
                _exit(0)
            }
        }
    }

    private func save(_ text: String) -> HelperEvent? {
        guard settings.historyLength != .nothing else { return nil }
        do {
            try DictationHistory.standard.add(SavedDictation(language: language, text: text), keeping: settings.historyLength)
            return nil
        } catch {
            return .problem("Tom couldn’t save this dictation: \(error.localizedDescription)")
        }
    }
}
