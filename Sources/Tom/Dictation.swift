import AVFAudio
import Foundation
import TomCore

/// One dictation, from the microphone to the pasted text. It runs in a process of its own, because tinyasr keeps
/// most of its memory after its models are freed and only exiting gives that back.
final class Dictation {
    /// People let go of the shortcut while their last word is still sounding.
    private static let extraRecording = 0.15
    private static let longestWaitForSound = 3.0
    /// The microphone must not stay on if macOS never reports that the shortcut was let go.
    private static let longestDictation = 300.0

    private let microphone = Microphone()
    private let transcriber: Transcriber
    private var isListening = false
    private var isFinishing = false

    private init(_ language: Language) {
        transcriber = Transcriber(language) { Self.end(.problem($0.localizedDescription)) }
    }

    /// Records until standard input closes.
    static func run(_ language: Language) {
        switch AVAudioApplication.shared.recordPermission {
        case .granted:
            let dictation = Dictation(language)
            dictation.start()
            withExtendedLifetime(dictation) { RunLoop.main.run() }
        case .undetermined:
            report(.askingForMicrophone)
            AVAudioApplication.requestRecordPermission { isAllowed in
                if !isAllowed { report(.microphoneOff) }
                _exit(0)
            }
            RunLoop.main.run()
        default:
            end(.microphoneOff)
        }
    }

    private func start() {
        microphone.onSound = { [unowned self] in hear($0) }
        microphone.onDisconnect = { [unowned self] in
            finish(endingWith: .problem("The microphone was disconnected, so the text may be cut short."))
        }
        do { try microphone.start() } catch { Self.end(.problem(error.localizedDescription)) }

        DispatchQueue.main.asyncAfter(deadline: .now() + Self.longestWaitForSound) { [unowned self] in
            if !isListening { Self.end(.problem("The microphone isn’t sending any sound.")) }
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + Self.longestDictation) { [unowned self] in finish() }
        FileHandle.standardInput.readabilityHandler = { [unowned self] input in
            guard input.availableData.isEmpty else { return }
            input.readabilityHandler = nil
            DispatchQueue.main.asyncAfter(deadline: .now() + Self.extraRecording) { self.finish() }
        }
    }

    private func hear(_ sound: [Float]) {
        if !isListening {
            isListening = true
            Self.report(.listening)
        }
        transcriber.add(sound)
    }

    private func finish(endingWith notice: DictationEvent? = nil) {
        guard !isFinishing else { return }
        isFinishing = true
        microphone.stop()
        // Sound that arrived just before the stop is still queued ahead of this.
        DispatchQueue.main.async {
            self.transcriber.finish { text in
                Self.report(text.isEmpty ? .nothingHeard : Paster.paste(text + " "))
                if let notice { Self.report(notice) }
                _exit(0)
            }
        }
    }

    private static func report(_ event: DictationEvent) {
        FileHandle.standardOutput.write(Data((event.line + "\n").utf8))
    }

    private static func end(_ event: DictationEvent) -> Never {
        report(event)
        _exit(0)
    }
}
