/// What a dictation or meeting process tells the menu bar app, one line each on standard output.
public enum HelperEvent: Equatable {
    case listening
    case askingForMicrophone
    case microphoneOff
    case problem(String)

    case pasted
    case copied
    case nothingHeard

    case meetingChanged
    case othersNotHeard
    /// Something is wrong, but the meeting is still being recorded.
    case warning(String)
    case meetingSaved
    case callEnded

    private static let withoutDetails: [(line: String, event: HelperEvent)] = [
        ("listening", .listening), ("asking for microphone", .askingForMicrophone), ("microphone off", .microphoneOff),
        ("pasted", .pasted), ("copied", .copied), ("nothing heard", .nothingHeard),
        ("meeting changed", .meetingChanged), ("others not heard", .othersNotHeard),
        ("meeting saved", .meetingSaved), ("call ended", .callEnded),
    ]
    private static let problemPrefix = "problem: "
    private static let warningPrefix = "warning: "

    /// Whether the dictation or meeting is over.
    public var isFinal: Bool {
        switch self {
        case .listening, .meetingChanged, .othersNotHeard, .warning: false
        default: true
        }
    }

    public init?(line: String) {
        if let match = Self.withoutDetails.first(where: { $0.line == line }) {
            self = match.event
        } else if line.hasPrefix(Self.problemPrefix) {
            self = .problem(String(line.dropFirst(Self.problemPrefix.count)))
        } else if line.hasPrefix(Self.warningPrefix) {
            self = .warning(String(line.dropFirst(Self.warningPrefix.count)))
        } else {
            return nil
        }
    }

    public var line: String {
        switch self {
        case .problem(let message): Self.problemPrefix + message.replacing("\n", with: " ")
        case .warning(let message): Self.warningPrefix + message.replacing("\n", with: " ")
        default: Self.withoutDetails.first { $0.event == self }?.line ?? ""
        }
    }
}

/// What the window asks the menu bar app to do.
public enum WindowRequest: String, Sendable {
    case startOrStopMeeting
    case useNewShortcuts
    /// The user is picking a shortcut, so the current ones must not react.
    case pauseShortcuts
    case askToPaste
}

/// What the menu bar app tells the window.
public enum WindowUpdate: String, Sendable {
    case dictationsChanged
    case meetingsChanged
    case comeToFront
}
