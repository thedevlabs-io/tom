/// What a dictation or meeting process tells the menu bar app, one line each on standard output.
public enum HelperEvent: Equatable {
    case listening
    case askingForMicrophone
    /// The user has just allowed it, but the key that started the dictation was let go long ago.
    case microphoneAllowed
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
    case meetingWentQuiet

    private static let withoutDetails: [(line: String, event: HelperEvent)] = [
        ("listening", .listening), ("asking for microphone", .askingForMicrophone),
        ("microphone allowed", .microphoneAllowed), ("microphone off", .microphoneOff),
        ("pasted", .pasted), ("copied", .copied), ("nothing heard", .nothingHeard),
        ("meeting changed", .meetingChanged), ("others not heard", .othersNotHeard),
        ("meeting saved", .meetingSaved), ("call ended", .callEnded), ("meeting went quiet", .meetingWentQuiet),
    ]
    private static let problemPrefix = "problem: "
    private static let warningPrefix = "warning: "

    /// Whether the dictation or meeting is over.
    public var isFinal: Bool {
        switch self {
        case .listening, .askingForMicrophone, .meetingChanged, .othersNotHeard, .warning: false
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
    /// Shortcuts, or the languages that they are for, have changed.
    case useNewShortcuts
    /// The user is picking a shortcut, so the current ones must not react.
    case pauseShortcuts
    case askToPaste
}

/// What the menu bar app tells the window, one line each.
public enum WindowUpdate: Equatable, Sendable {
    case dictationsChanged
    case meetingsChanged
    case comeToFront
    /// The user wants to use a language that isn't downloaded yet.
    case showLanguages
    /// Something the user should read.
    case notice(String)

    private static let withoutDetails: [String: WindowUpdate] = [
        "dictations changed": .dictationsChanged, "meetings changed": .meetingsChanged, "come to front": .comeToFront,
        "show languages": .showLanguages,
    ]
    private static let noticePrefix = "notice: "

    public init?(line: String) {
        if let update = Self.withoutDetails[line] {
            self = update
        } else if line.hasPrefix(Self.noticePrefix) {
            self = .notice(String(line.dropFirst(Self.noticePrefix.count)))
        } else {
            return nil
        }
    }

    public var line: String {
        if case .notice(let text) = self { return Self.noticePrefix + text.replacing("\n", with: " ") }
        return Self.withoutDetails.first { $0.value == self }?.key ?? ""
    }
}
