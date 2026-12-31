import Foundation
import TomCore

/// Downloads and removes the files that Tom needs for each language.
final class LanguagesModel: NSObject, ObservableObject, URLSessionDownloadDelegate {
    enum State: Equatable {
        case missing
        case downloading(Double)
        case checking
        case ready
        case failed(String)
    }

    @Published private(set) var states: [Language: State]
    private var tasks: [Language: URLSessionDownloadTask] = [:]
    private lazy var session = URLSession(configuration: .ephemeral, delegate: self, delegateQueue: .main)

    override init() {
        states = Dictionary(uniqueKeysWithValues: Language.allCases.map {
            ($0, SpeechModel.of($0).isInstalled ? .ready : .missing)
        })
    }

    var isBusy: Bool { !tasks.isEmpty || states.values.contains(.checking) }
    var hasLanguage: Bool { states.values.contains(.ready) }

    func download(_ language: Language) {
        guard tasks[language] == nil else { return }
        let task = session.downloadTask(with: SpeechModel.of(language).source)
        task.taskDescription = language.rawValue
        tasks[language] = task
        states[language] = .downloading(0)
        task.resume()
    }

    func cancel(_ language: Language) {
        tasks[language]?.cancel()
        tasks[language] = nil
        states[language] = .missing
    }

    func cancelAll() {
        tasks.keys.forEach(cancel)
    }

    func remove(_ language: Language) {
        do {
            try SpeechModel.of(language).remove()
            states[language] = .missing
            MenuBarLink.send(.useNewShortcuts)
        } catch {
            states[language] = .failed("Tom couldn’t remove it: \(error.localizedDescription)")
        }
    }

    // MARK: - Download

    func urlSession(
        _ session: URLSession, downloadTask task: URLSessionDownloadTask, didWriteData: Int64, totalBytesWritten written: Int64,
        totalBytesExpectedToWrite: Int64
    ) {
        guard let language = language(of: task), tasks[language] == task else { return }
        states[language] = .downloading(min(1, Double(written) / Double(SpeechModel.of(language).downloadSize)))
    }

    func urlSession(_ session: URLSession, downloadTask task: URLSessionDownloadTask, didFinishDownloadingTo location: URL) {
        guard let language = language(of: task), tasks[language] == task else { return }
        guard (task.response as? HTTPURLResponse)?.statusCode == 200 else {
            return fail(language, "The server didn’t send the file. Please try again later.")
        }
        // macOS deletes the download when this returns.
        let kept = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
        do { try FileManager.default.moveItem(at: location, to: kept) } catch { return fail(language, error.localizedDescription) }
        tasks[language] = nil
        states[language] = .checking
        DispatchQueue.global(qos: .userInitiated).async {
            let result = Result { try SpeechModel.of(language).install(from: kept) }
            try? FileManager.default.removeItem(at: kept)
            DispatchQueue.main.async { self.finish(language, result) }
        }
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        guard let error, let language = language(of: task), tasks[language] == task else { return }
        fail(language, error.localizedDescription)
    }

    private func finish(_ language: Language, _ result: Result<Void, Error>) {
        switch result {
        case .success:
            states[language] = .ready
            MenuBarLink.send(.useNewShortcuts)
        case .failure(let error):
            fail(language, error.localizedDescription)
        }
    }

    private func fail(_ language: Language, _ message: String) {
        tasks[language] = nil
        states[language] = .failed(message)
    }

    private func language(of task: URLSessionTask) -> Language? { task.taskDescription.flatMap(Language.init) }
}

extension Language {
    var summary: String {
        switch self {
        case .english: "For everything you say in English."
        case .tanglish: "Tamil mixed with English, written in English letters."
        }
    }
}
