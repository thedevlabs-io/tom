import AVFAudio
import Foundation
import TomCore

/// Transcribes a recording the way a live dictation would, to test and measure without a microphone.
enum FileTranscription {
    static func run(_ file: URL, _ language: Language, model: SpeechModel?) {
        let transcriber = Transcriber(language, model: model ?? Settings().usableModel(for: language)) { _ in }
        do { try readSound(in: file, into: transcriber) } catch { fail(error) }
        transcriber.finish(within: .greatestFiniteMagnitude) { text, failure in
            print(text)
            if let failure { fail(failure) }
            exit(0)
        }
        RunLoop.main.run()
    }

    private static func readSound(in file: URL, into transcriber: Transcriber) throws {
        guard let audio = try? AVAudioFile(forReading: file) else {
            throw Failure("Tom can’t open \(file.lastPathComponent).")
        }
        let format = audio.processingFormat
        guard format.sampleRate == Double(PieceCutter.sampleRate), format.channelCount == 1,
              let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(Microphone.samplesPerBuffer)),
              let samples = buffer.floatChannelData?[0]
        else {
            throw Failure("\(file.lastPathComponent) isn’t a 16 kHz mono recording.")
        }
        while audio.framePosition < audio.length {
            try audio.read(into: buffer)
            transcriber.add(Array(UnsafeBufferPointer(start: samples, count: Int(buffer.frameLength))))
        }
    }

    private static func fail(_ error: Error) -> Never {
        FileHandle.standardError.write(Data((error.localizedDescription + "\n").utf8))
        exit(1)
    }
}
