import Foundation
import TomCore

/// Another copy of Tom that handles one dictation, as the menu bar app sees it.
final class DictationProcess {
    /// Even a long last piece takes well under a second.
    private static let longestWaitForText = 15.0

    /// Called on the main queue.
    var onEvent: (DictationEvent) -> Void = { _ in }

    private let process = Process()
    private let input = Pipe()
    private var unreadOutput = Data()
    private var hasOutcome = false

    init(arguments: [String]) throws {
        let output = Pipe()
        process.executableURL = Bundle.main.executableURL
        process.arguments = arguments
        process.standardInput = input
        process.standardOutput = output
        try process.run()

        // Holds on to self until the process closes its output, which it does by exiting.
        output.fileHandleForReading.readabilityHandler = { [self] handle in
            let data = handle.availableData
            if data.isEmpty { handle.readabilityHandler = nil }
            DispatchQueue.main.async { data.isEmpty ? self.processEnded() : self.read(data) }
        }
    }

    /// Stops recording and lets the process write the text. A stuck process could keep the microphone on, so it is ended.
    func finish() {
        try? input.fileHandleForWriting.close()
        DispatchQueue.main.asyncAfter(deadline: .now() + Self.longestWaitForText) { [weak self] in
            guard let self, !self.hasOutcome else { return }
            self.process.terminate()
        }
    }

    func cancel() {
        hasOutcome = true
        process.terminate()
    }

    private func read(_ data: Data) {
        unreadOutput += data
        while let lineEnd = unreadOutput.firstIndex(of: UInt8(ascii: "\n")) {
            let line = String(decoding: unreadOutput[..<lineEnd], as: UTF8.self)
            unreadOutput = Data(unreadOutput[(lineEnd + 1)...])
            guard let event = DictationEvent(line: line) else { continue }
            hasOutcome = hasOutcome || event != .listening
            onEvent(event)
        }
    }

    private func processEnded() {
        if !hasOutcome { onEvent(.problem("The dictation stopped unexpectedly. Please try again.")) }
    }
}
