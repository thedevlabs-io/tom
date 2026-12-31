import Foundation

/// Where TOM keeps dictations and meetings. Only this user can open the folder.
public enum Storage {
    public static let folder = URL.applicationSupportDirectory.appending(path: "TOM")

    static func createFolder(at url: URL) throws {
        try FileManager.default.createDirectory(
            at: url, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700]
        )
    }

    /// Runs the work while no other TOM process is inside `locked` for the same folder.
    static func locked<Result>(_ folder: URL, _ work: () throws -> Result) throws -> Result {
        try createFolder(at: folder)
        let lock = open(folder.appending(path: ".lock").path, O_CREAT | O_RDWR, 0o600)
        guard lock >= 0 else { throw CocoaError(.fileWriteNoPermission) }
        // Closing the file also gives up the lock.
        defer { close(lock) }
        flock(lock, LOCK_EX)
        return try work()
    }
}
