import Foundation

/// Something went wrong, in words for the user.
public struct Failure: LocalizedError {
    public let errorDescription: String?

    public init(_ description: String) {
        errorDescription = description
    }
}
