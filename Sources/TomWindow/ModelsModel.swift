import Foundation
import TomCore

/// Downloads, chooses and removes the models that understand speech.
final class ModelsModel: NSObject, ObservableObject, URLSessionDownloadDelegate {
    enum State: Equatable {
        case missing
        case downloading(Double)
        case checking
        /// The model is used for the first time.
        case preparing
        case ready
        case failed(String)
    }

    @Published private(set) var states: [SpeechModel.ID: State]
    private let settings: Settings
    private var tasks: [SpeechModel.ID: URLSessionDownloadTask] = [:]
    private lazy var session = URLSession(configuration: .ephemeral, delegate: self, delegateQueue: .main)

    init(settings: Settings = Settings()) {
        self.settings = settings
        states = Dictionary(uniqueKeysWithValues: SpeechModel.all.map { ($0.id, $0.isInstalled ? .ready : .missing) })
    }

    var isBusy: Bool { !tasks.isEmpty || states.values.contains { $0 == .checking || $0 == .preparing } }
    var hasModel: Bool { states.values.contains(.ready) }

    func hasModel(for language: Language) -> Bool { settings.usableModel(for: language) != nil }
    func isInUse(_ model: SpeechModel) -> Bool { settings.usableModel(for: model.language) == model }

    func use(_ model: SpeechModel) {
        objectWillChange.send()
        settings.use(model)
        settings.synchronise()
    }

    func download(_ model: SpeechModel) {
        guard tasks[model.id] == nil else { return }
        let task = session.downloadTask(with: model.source)
        task.taskDescription = model.id
        tasks[model.id] = task
        states[model.id] = .downloading(0)
        task.resume()
    }

    func cancel(_ model: SpeechModel) {
        tasks[model.id]?.cancel()
        tasks[model.id] = nil
        states[model.id] = .missing
    }

    func cancelAll() {
        SpeechModel.all.filter { tasks[$0.id] != nil }.forEach(cancel)
    }

    func remove(_ model: SpeechModel) {
        do {
            try model.remove()
            states[model.id] = .missing
            MenuBarLink.send(.useNewShortcuts)
        } catch {
            states[model.id] = .failed("Tom couldn’t remove it: \(error.localizedDescription)")
        }
    }

    // MARK: - Download

    func urlSession(
        _ session: URLSession, downloadTask task: URLSessionDownloadTask, didWriteData: Int64, totalBytesWritten written: Int64,
        totalBytesExpectedToWrite: Int64
    ) {
        guard let model = model(of: task) else { return }
        // Every percent is enough. A big file reports many thousand times.
        let progress = (Double(written) / Double(model.downloadSize) * 100).rounded(.down) / 100
        if states[model.id] != .downloading(progress) { states[model.id] = .downloading(min(1, progress)) }
    }

    func urlSession(_ session: URLSession, downloadTask task: URLSessionDownloadTask, didFinishDownloadingTo location: URL) {
        guard let model = model(of: task) else { return }
        guard (task.response as? HTTPURLResponse)?.statusCode == 200 else {
            return fail(model, "The server didn’t send the file. Please try again later.")
        }
        // macOS deletes the download when this returns.
        let kept = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
        do { try FileManager.default.moveItem(at: location, to: kept) } catch { return fail(model, error.localizedDescription) }
        tasks[model.id] = nil
        states[model.id] = .checking
        DispatchQueue.global(qos: .userInitiated).async {
            let result = Result {
                try model.install(from: kept)
                if model.engine == .transcribe { try self.prepare(model) }
            }
            try? FileManager.default.removeItem(at: kept)
            DispatchQueue.main.async { self.finish(model, result) }
        }
    }

    private func prepare(_ model: SpeechModel) throws {
        DispatchQueue.main.async { self.states[model.id] = .preparing }
        do {
            try EngineProcess.prepare(model)
        } catch {
            try? model.remove()
            throw error
        }
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        guard let error, let model = model(of: task) else { return }
        fail(model, error.localizedDescription)
    }

    /// Whoever downloads a model wants to use it.
    private func finish(_ model: SpeechModel, _ result: Result<Void, Error>) {
        switch result {
        case .success:
            states[model.id] = .ready
            use(model)
            MenuBarLink.send(.useNewShortcuts)
        case .failure(let error):
            fail(model, error.localizedDescription)
        }
    }

    private func fail(_ model: SpeechModel, _ message: String) {
        tasks[model.id] = nil
        states[model.id] = .failed(message)
    }

    /// Nothing for a task that was cancelled.
    private func model(of task: URLSessionTask) -> SpeechModel? {
        guard let id = task.taskDescription, tasks[id] == task else { return nil }
        return SpeechModel.with(id: id)
    }
}
