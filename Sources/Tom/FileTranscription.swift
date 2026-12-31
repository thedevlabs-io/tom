import AVFAudio
import Foundation
import TomCore

/// Transcribes a recording the way a live dictation would, to test and measure without a microphone.
enum FileTranscription {
    static func run(_ file: URL, _ language: Language) {
        let transcriber = Transcriber(language)
        do {
            var sound = try samples(in: file)[...]
            while !sound.isEmpty {
                transcriber.add(Array(sound.prefix(PieceCutter.sampleRate / 20)))
                sound = sound.dropFirst(PieceCutter.sampleRate / 20)
            }
        } catch {
            fail(error)
        }
        transcriber.finish { result in
            switch result {
            case .success(let text): print(text)
            case .failure(let error): fail(error)
            }
            exit(0)
        }
        RunLoop.main.run()
    }

    private static func samples(in file: URL) throws -> [Float] {
        let audio = try AVAudioFile(forReading: file)
        let format = audio.processingFormat
        guard format.sampleRate == Double(PieceCutter.sampleRate), format.channelCount == 1,
              let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(audio.length)),
              let channel = buffer.floatChannelData?[0]
        else {
            throw Failure("\(file.lastPathComponent) isn’t a 16 kHz mono recording.")
        }
        try audio.read(into: buffer)
        return Array(UnsafeBufferPointer(start: channel, count: Int(buffer.frameLength)))
    }

    private static func fail(_ error: Error) -> Never {
        FileHandle.standardError.write(Data((error.localizedDescription + "\n").utf8))
        exit(1)
    }
}
