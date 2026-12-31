/// Notices the end of a call, from which apps use the microphone and play sound.
public struct CallWatcher {
    public struct Activity {
        let app: Int32
        let usesMicrophone: Bool
        public let playsSound: Bool

        public init(app: Int32, usesMicrophone: Bool, playsSound: Bool) {
            self.app = app
            self.usesMicrophone = usesMicrophone
            self.playsSound = playsSound
        }
    }

    /// Dictation apps also do both at once, but not for this long.
    private static let shortestCall = 30.0
    private static let longestBreak = 30.0

    private var doingBothSince: [Int32: Double] = [:]
    private var callApps: Set<Int32> = []
    private var quietSince: Double?

    public init() {}

    /// Whether every app that was in a call has been quiet for a while. Someone on mute still hears the others, so
    /// muting doesn't count.
    public mutating func hasCallEnded(_ activities: [Activity], at time: Double) -> Bool {
        for activity in activities {
            guard activity.usesMicrophone && activity.playsSound else {
                doingBothSince[activity.app] = nil
                continue
            }
            let start = doingBothSince[activity.app, default: time]
            doingBothSince[activity.app] = start
            if time - start >= Self.shortestCall { callApps.insert(activity.app) }
        }
        // The call may have moved to another app, which counts from its first moment.
        let isInCall = activities.contains { $0.usesMicrophone && $0.playsSound || callApps.contains($0.app) && ($0.usesMicrophone || $0.playsSound) }
        guard !callApps.isEmpty, !isInCall else {
            quietSince = nil
            return false
        }
        let start = quietSince ?? time
        quietSince = start
        return time - start >= Self.longestBreak
    }
}
