import Foundation

/// Downloads a file of a known size, and continues where an earlier try stopped.
public final class FileDownload: NSObject, URLSessionDataDelegate {
    private let source: URL
    private let size: Int
    /// What has arrived so far. It stays when the download stops for any reason but `discard`.
    private let part: URL
    private let onProgress: (Double) -> Void
    private let onEnd: (Error?) -> Void

    // Used on the session's queue once the download has started.
    private var file: FileHandle?
    private var received = 0
    private var failure: Error?
    private var isDiscarded = false
    private let configuration: URLSessionConfiguration
    private lazy var session = URLSession(configuration: configuration, delegate: self, delegateQueue: nil)

    /// The closures are called on the main queue, `onEnd` once, unless the download is discarded.
    public init(
        of source: URL, size: Int, to part: URL, configuration: URLSessionConfiguration = .ephemeral,
        onProgress: @escaping (Double) -> Void, onEnd: @escaping (Error?) -> Void
    ) {
        self.source = source
        self.size = size
        self.part = part
        self.configuration = configuration
        self.onProgress = onProgress
        self.onEnd = onEnd
    }

    public func start() throws {
        if !FileManager.default.fileExists(atPath: part.path) { try Data().write(to: part) }
        let file = try FileHandle(forWritingTo: part)
        received = Int(try file.seekToEnd())
        guard received < size else { return DispatchQueue.main.async { self.onEnd(nil) } }
        try checkSpace(for: size - received)
        self.file = file
        var request = URLRequest(url: source)
        if received > 0 { request.setValue("bytes=\(received)-", forHTTPHeaderField: "Range") }
        session.dataTask(with: request).resume()
    }

    /// Stops the download and deletes what has arrived. It waits for that, because the next download uses the same file.
    public func discard() {
        let stop = BlockOperation { [self] in
            isDiscarded = true
            session.invalidateAndCancel()
            try? file?.close()
            file = nil
            try? FileManager.default.removeItem(at: part)
        }
        session.delegateQueue.addOperations([stop], waitUntilFinished: true)
    }

    private func checkSpace(for bytes: Int) throws {
        let values = try part.resourceValues(forKeys: [.volumeAvailableCapacityForImportantUsageKey, .volumeAvailableCapacityKey])
        // The first one also counts what macOS would clear away, but it is 0 for other disks.
        let free = max(values.volumeAvailableCapacityForImportantUsage ?? 0, Int64(values.volumeAvailableCapacity ?? 0))
        guard free < Int64(bytes) else { return }
        let missing = (Int64(bytes) - free).formatted(.byteCount(style: .file))
        throw Failure("There isn’t enough space on this Mac. Free up \(missing) and try again.")
    }

    // MARK: - Session

    public func urlSession(
        _ session: URLSession, dataTask: URLSessionDataTask, didReceive response: URLResponse,
        completionHandler: @escaping (URLSession.ResponseDisposition) -> Void
    ) {
        // A length of -1 means that the server didn't name it.
        let length = Int(response.expectedContentLength)
        switch (response as? HTTPURLResponse)?.statusCode {
        case 206 where [size - received, -1].contains(length):
            completionHandler(.allow)
        case 200 where [size, -1].contains(length):
            // This server starts from the beginning again.
            keep { try file?.truncate(atOffset: 0) }
            received = 0
            completionHandler(failure == nil ? .allow : .cancel)
        default:
            failure = Failure("The server didn’t send the file. Please try again later.")
            completionHandler(.cancel)
        }
    }

    public func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive data: Data) {
        guard !isDiscarded, failure == nil else { return }
        keep { try file?.write(contentsOf: data) }
        received += data.count
        guard failure == nil else { return dataTask.cancel() }
        let progress = min(1, Double(received) / Double(size))
        DispatchQueue.main.async { self.onProgress(progress) }
    }

    public func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        session.finishTasksAndInvalidate()
        try? file?.close()
        file = nil
        guard !isDiscarded else { return }
        let result = failure ?? error ?? (received == size ? nil : Failure("The download stopped too early. Please try again."))
        DispatchQueue.main.async { self.onEnd(result) }
    }

    /// Remembers why the file couldn't be written, such as a full disk.
    private func keep(_ change: () throws -> Void) {
        do { try change() } catch { failure = error }
    }
}
