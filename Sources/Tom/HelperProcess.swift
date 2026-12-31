import Foundation

/// Another copy of Tom that runs a dictation, a meeting or the window. Calls back on the main queue.
final class HelperProcess {
    var onLine: (String) -> Void = { _ in }
    var onEnd: () -> Void = {}
    /// Set once the process has said how it ended, so that a crash can be told apart.
    var isExpectedToEnd = false

    private let process = Process()
    private let input = Pipe()
    private var unreadOutput = Data()
    private var hasEnded = false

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
            DispatchQueue.main.async { data.isEmpty ? self.end() : self.read(data) }
        }
    }

    func send(_ line: String) {
        try? input.fileHandleForWriting.write(contentsOf: Data((line + "\n").utf8))
    }

    /// Asks the process to stop recording and write what it heard. A stuck process could keep the microphone on, so it
    /// is ended after a while.
    func finish(within seconds: Double) {
        try? input.fileHandleForWriting.close()
        DispatchQueue.main.asyncAfter(deadline: .now() + seconds) { [weak self] in
            guard let self, !self.hasEnded else { return }
            self.process.terminate()
        }
    }

    func cancel() {
        onLine = { _ in }
        isExpectedToEnd = true
        process.terminate()
    }

    private func read(_ data: Data) {
        unreadOutput += data
        while let lineEnd = unreadOutput.firstIndex(of: UInt8(ascii: "\n")) {
            let line = String(decoding: unreadOutput[..<lineEnd], as: UTF8.self)
            unreadOutput = Data(unreadOutput[(lineEnd + 1)...])
            onLine(line)
        }
    }

    private func end() {
        hasEnded = true
        onEnd()
    }
}
