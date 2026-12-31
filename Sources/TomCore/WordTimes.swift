/// Times for words of a model that only says when a sentence starts and ends.
public enum WordTimes {
    /// Shares the time by the length of the words. Nobody speaks in a pause, so only the time with a voice counts.
    public static func spread(
        _ words: [String], over sentence: Range<Double>, during speech: [Range<Double>]
    ) -> [RecognisedWord] {
        let spoken = speech.map { $0.clamped(to: sentence) }.filter { !$0.isEmpty }
        let voice = spoken.isEmpty ? [sentence] : spoken
        let duration = voice.reduce(0) { $0 + $1.upperBound - $1.lowerBound }, length = words.reduce(0) { $0 + $1.count }
        var position = 0
        return words.map { word in
            let start = moment(after: duration * Double(position) / Double(length), of: voice, isEnd: false)
            position += word.count
            return RecognisedWord(
                word, start: start, end: moment(after: duration * Double(position) / Double(length), of: voice, isEnd: true))
        }
    }

    /// When this much of the speech is over. At a pause, a word ends before it and the next one starts after it.
    private static func moment(after time: Double, of voice: [Range<Double>], isEnd: Bool) -> Double {
        var left = time
        for part in voice {
            let duration = part.upperBound - part.lowerBound
            if left < duration || (isEnd && left <= duration + 1e-9) { return part.lowerBound + min(left, duration) }
            left -= duration
        }
        return voice.last?.upperBound ?? time
    }
}
