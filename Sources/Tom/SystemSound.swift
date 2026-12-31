import AVFAudio
import CoreAudio
import TomCore

/// Records everything the Mac plays, as 16 kHz mono sound. Calls back on the main queue.
final class SystemSound {
    var onSound: ([Float]) -> Void = { _ in }
    /// Stays false while macOS doesn't allow Tom to hear other apps: it then delivers silence.
    private(set) var hasHeardSound: Bool
    /// Headphones can change the format while they play, for example when their microphone opens.
    var onFormatChange: () -> Void = {}

    private let delivery = DispatchQueue(label: "system sound", qos: .userInitiated)
    private let control = DispatchQueue(label: "system sound control")
    // Used on the control queue only.
    private var tap = AudioObjectID(kAudioObjectUnknown)
    private var device = AudioObjectID(kAudioObjectUnknown)
    private var callback: AudioDeviceIOProcID?

    init(hasHeardSound: Bool = false) {
        self.hasHeardSound = hasHeardSound
    }

    /// Core Audio may wait for an app to play something before it starts, so this doesn't block. Calls back on the main
    /// queue if it fails.
    func start(onFailure: @escaping (Error) -> Void) {
        control.async { [self] in
            do { try open() } catch {
                close()
                DispatchQueue.main.async { onFailure(error) }
            }
        }
    }

    func stop() {
        control.async { [self] in close() }
    }

    private func open() throws {
        let description = CATapDescription(monoGlobalTapButExcludeProcesses: [])
        description.name = "Tom"
        description.isPrivate = true
        try check(AudioHardwareCreateProcessTap(description, &tap))
        guard var format = tap.value(kAudioTapPropertyFormat, or: AudioStreamBasicDescription()),
              let played = AVAudioFormat(streamDescription: &format),
              let wanted = AVAudioFormat(standardFormatWithSampleRate: Double(PieceCutter.sampleRate), channels: 1),
              let converter = AVAudioConverter(from: played, to: wanted)
        else { throw Failure("macOS delivers the sound of other apps in a format Tom can’t use.") }
        watchFormat()

        let settings: [String: Any] = [
            kAudioAggregateDeviceNameKey: "Tom",
            kAudioAggregateDeviceUIDKey: UUID().uuidString,
            kAudioAggregateDeviceIsPrivateKey: true,
            kAudioAggregateDeviceTapAutoStartKey: true,
            kAudioAggregateDeviceTapListKey: [
                [kAudioSubTapUIDKey: description.uuid.uuidString, kAudioSubTapDriftCompensationKey: true],
            ],
        ]
        try check(AudioHardwareCreateAggregateDevice(settings as CFDictionary, &device))
        try check(AudioDeviceCreateIOProcIDWithBlock(&callback, device, delivery) { [weak self] _, input, _, _, _ in
            self?.deliver(input, converter)
        })
        try check(AudioDeviceStart(device, callback))
    }

    private func watchFormat() {
        var address = AudioObjectID.address(kAudioTapPropertyFormat)
        AudioObjectAddPropertyListenerBlock(tap, &address, .main) { [weak self] _, _ in self?.onFormatChange() }
    }

    private func close() {
        if let callback {
            AudioDeviceStop(device, callback)
            AudioDeviceDestroyIOProcID(device, callback)
        }
        if device != kAudioObjectUnknown { AudioHardwareDestroyAggregateDevice(device) }
        if tap != kAudioObjectUnknown { AudioHardwareDestroyProcessTap(tap) }
        (callback, device, tap) = (nil, AudioObjectID(kAudioObjectUnknown), AudioObjectID(kAudioObjectUnknown))
    }

    private func deliver(_ input: UnsafePointer<AudioBufferList>, _ converter: AVAudioConverter) {
        guard let played = AVAudioPCMBuffer(pcmFormat: converter.inputFormat, bufferListNoCopy: input), played.frameLength > 0
        else { return }
        let ratio = converter.outputFormat.sampleRate / converter.inputFormat.sampleRate
        let capacity = AVAudioFrameCount(Double(played.frameLength) * ratio) + 32
        guard let converted = AVAudioPCMBuffer(pcmFormat: converter.outputFormat, frameCapacity: capacity) else { return }

        var isUsed = false
        converter.convert(to: converted, error: nil) { _, status in
            status.pointee = isUsed ? .noDataNow : .haveData
            defer { isUsed = true }
            return isUsed ? nil : played
        }
        guard converted.frameLength > 0, let samples = converted.floatChannelData?[0] else { return }
        let sound = Array(UnsafeBufferPointer(start: samples, count: Int(converted.frameLength)))
        DispatchQueue.main.async { [self] in
            hasHeardSound = hasHeardSound || sound.contains { $0 != 0 }
            onSound(sound)
        }
    }

    private func check(_ status: OSStatus) throws {
        guard status == noErr else { throw Failure("Tom can’t record the sound of other apps (error \(status)).") }
    }
}
