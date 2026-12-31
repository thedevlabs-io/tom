/// What a dictation process tells the menu bar app, one line each on standard output.
public enum DictationEvent: Equatable {
    case listening
    case pasted
    case copied
    case nothingHeard
    case askingForMicrophone
    case microphoneOff
    case problem(String)

    private static let withoutDetails: [String: DictationEvent] = [
        "listening": .listening,
        "pasted": .pasted,
        "copied": .copied,
        "nothing heard": .nothingHeard,
        "asking for microphone": .askingForMicrophone,
        "microphone off": .microphoneOff,
    ]
    private static let problemPrefix = "problem: "

    public init?(line: String) {
        if let event = Self.withoutDetails[line] {
            self = event
        } else if line.hasPrefix(Self.problemPrefix) {
            self = .problem(String(line.dropFirst(Self.problemPrefix.count)))
        } else {
            return nil
        }
    }

    public var line: String {
        switch self {
        case .listening: "listening"
        case .pasted: "pasted"
        case .copied: "copied"
        case .nothingHeard: "nothing heard"
        case .askingForMicrophone: "asking for microphone"
        case .microphoneOff: "microphone off"
        case .problem(let message): Self.problemPrefix + message.replacing("\n", with: " ")
        }
    }
}
