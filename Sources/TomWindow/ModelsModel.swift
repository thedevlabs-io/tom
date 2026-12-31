import Foundation
import TomCore

/// Downloads, chooses and removes the models that understand speech.
final class ModelsModel: ObservableObject {
    enum State: Equatable {
        case missing
        /// A download stopped, and can go on from there.
        case paused(Double)
        case downloading(Double)
        case checking
        /// The model is used for the first time.
        case preparing
        case ready
        case failed(String)
    }

    @Published private(set) var states: [SpeechModel.ID: State]
    private let settings: Settings
    private var downloads: [SpeechModel.ID: FileDownload] = [:]
    private var isClosing = false

    init(settings: Settings = Settings()) {
        self.settings = settings
        states = Dictionary(uniqueKeysWithValues: SpeechModel.all.map { ($0.id, Self.state(of: $0)) })
    }

    private static func state(of model: SpeechModel) -> State {
        model.isInstalled ? .ready : model.partProgress.map(State.paused) ?? .missing
    }

    /// Whether closing the window would stop something. Not any more once the user has said that it may.
    var isBusy: Bool { !isClosing && (!downloads.isEmpty || states.values.contains { $0 == .checking || $0 == .preparing }) }
    var hasModel: Bool { states.values.contains(.ready) }

    func hasModel(for language: Language) -> Bool { settings.usableModel(for: language) != nil }
    func isInUse(_ model: SpeechModel) -> Bool { settings.usableModel(for: model.language) == model }

    func use(_ model: SpeechModel) {
        objectWillChange.send()
        settings.use(model)
        settings.synchronise()
    }

    /// Lets the window close. The next start continues the downloads from where they are.
    func stopForClosing() {
        isClosing = true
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

    func download(_ model: SpeechModel) {
        guard downloads[model.id] == nil else { return }
        let download = FileDownload(of: model.source, size: model.downloadSize, to: model.part) { [weak self] in
            self?.show(progress: $0, of: model)
        } onEnd: { [weak self] in self?.end(model, $0) }
        downloads[model.id] = download
        states[model.id] = .downloading(model.partProgress ?? 0)
        do {
            try SpeechModel.createFolder()
            try download.start()
        } catch {
            fail(model, error)
        }
    }

    /// Also deletes what has arrived so far.
    func cancel(_ model: SpeechModel) {
        if let download = downloads.removeValue(forKey: model.id) {
            download.discard()
        } else {
            try? FileManager.default.removeItem(at: model.part)
        }
        states[model.id] = .missing
    }

    private func show(progress: Double, of model: SpeechModel) {
        // Every percent is enough. A big file reports many thousand times.
        let progress = (progress * 100).rounded(.down) / 100
        guard downloads[model.id] != nil, states[model.id] != .downloading(progress) else { return }
        states[model.id] = .downloading(progress)
    }

    private func end(_ model: SpeechModel, _ failure: Error?) {
        guard downloads.removeValue(forKey: model.id) != nil else { return }
        if let failure { return fail(model, failure) }
        states[model.id] = .checking
        DispatchQueue.global(qos: .userInitiated).async {
            let result = Result {
                try model.install()
                if model.engine == .transcribe { try self.prepare(model) }
            }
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

    /// Whoever downloads a model wants to use it.
    private func finish(_ model: SpeechModel, _ result: Result<Void, Error>) {
        switch result {
        case .success:
            states[model.id] = .ready
            use(model)
            MenuBarLink.send(.useNewShortcuts)
        case .failure(let error):
            fail(model, error)
        }
    }

    private func fail(_ model: SpeechModel, _ error: Error) {
        downloads[model.id] = nil
        states[model.id] = .failed(error.localizedDescription)
    }
}
