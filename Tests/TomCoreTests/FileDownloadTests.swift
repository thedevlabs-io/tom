import Foundation
import TomCore
import Testing

@Suite(.serialized) final class FileDownloadTests {
    private let part = FileManager.default.temporaryDirectory.appending(path: "TomTests-\(UUID().uuidString)")
    private let content = Data((0..<200_000).map { UInt8(truncatingIfNeeded: $0 / 7) })

    deinit { try? FileManager.default.removeItem(at: part) }

    @Test func continuesWhereItStopped() async throws {
        Server.answer = { [content] in Server.part(of: content, for: $0) }
        try content.prefix(150_000).write(to: part)
        #expect(try await download() == nil)
        #expect(try Data(contentsOf: part) == content)
        #expect(Server.requests == ["bytes=150000-"])
        // Nothing is left to ask for.
        #expect(try await download() == nil)
        #expect(Server.requests.count == 1)
    }

    @Test func startsAgainIfTheServerDoes() async throws {
        Server.answer = { [content] _ in (200, content) }
        try Data(repeating: 1, count: 1000).write(to: part)
        #expect(try await download() == nil)
        #expect(try Data(contentsOf: part) == content)
    }

    @Test func keepsWhatHasArrivedAfterAFailure() async throws {
        Server.answer = { [content] _ in (206, content[5000..<9000]) }
        try content.prefix(5000).write(to: part)
        #expect(try await download() != nil)
        #expect(try Data(contentsOf: part) == content.prefix(9000))
        Server.answer = { _ in (404, Data("Not found".utf8)) }
        #expect(try await download() != nil)
        #expect(try Data(contentsOf: part).count == 9000)
    }

    @Test func leavesNothingBehindWhenItIsDiscarded() async throws {
        Server.answer = { [content] _ in (200, content) }
        let download = FileDownload(of: URL(string: "https://example.com/file")!, size: content.count, to: part, configuration: Server.configuration) { _ in } onEnd: { _ in }
        try download.start()
        download.discard()
        #expect(!FileManager.default.fileExists(atPath: part.path))
    }

    /// Returns why the download failed.
    private func download() async throws -> Error? {
        try await withCheckedThrowingContinuation { continuation in
            let download = FileDownload(of: URL(string: "https://example.com/file")!, size: content.count, to: part, configuration: Server.configuration) { _ in } onEnd: {
                continuation.resume(returning: $0)
            }
            do { try download.start() } catch { continuation.resume(throwing: error) }
        }
    }
}

/// Takes the place of the internet.
private final class Server: URLProtocol {
    nonisolated(unsafe) static var answer: (String?) -> (status: Int, body: Data) = { _ in (404, Data()) } { didSet { requests = [] } }
    nonisolated(unsafe) static var requests: [String?] = []

    static var configuration: URLSessionConfiguration {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.protocolClasses = [Server.self]
        return configuration
    }

    static func part(of content: Data, for range: String?) -> (Int, Data) {
        let start = range.flatMap { Int($0.dropFirst("bytes=".count).dropLast()) }
        return start.map { (206, content[$0...]) } ?? (200, content)
    }

    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
    override func stopLoading() {}

    override func startLoading() {
        let range = request.value(forHTTPHeaderField: "Range")
        Self.requests.append(range)
        let (status, body) = Self.answer(range)
        guard let url = request.url, let response = HTTPURLResponse(url: url, statusCode: status, httpVersion: nil, headerFields: nil) else { return }
        client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
        client?.urlProtocol(self, didLoad: body)
        client?.urlProtocolDidFinishLoading(self)
    }
}
