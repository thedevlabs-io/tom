import AppKit
import TomCore

/// The connection to the menu bar app, which opened this window.
enum MenuBarLink {
    static func send(_ request: WindowRequest) {
        try? FileHandle.standardOutput.write(contentsOf: Data((request.rawValue + "\n").utf8))
    }

    /// Calls back on the main queue. When the menu bar app quits, so does the window.
    static func onUpdate(_ handle: @escaping (WindowUpdate) -> Void) {
        FileHandle.standardInput.readabilityHandler = { input in
            let data = input.availableData
            if data.isEmpty { input.readabilityHandler = nil }
            DispatchQueue.main.async {
                if data.isEmpty {
                    WindowModel.shared.saveDrafts()
                    exit(0)
                }
                String(decoding: data, as: UTF8.self).split(separator: "\n")
                    .compactMap { WindowUpdate(line: String($0)) }
                    .forEach(handle)
            }
        }
    }
}
