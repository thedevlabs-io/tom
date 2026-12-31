import AudioToolbox
import CoreAudio
import Foundation
import TomCore

/// Records a microphone as 16 kHz mono sound, the format tinyasr takes. Calls back on the main queue.
final class Microphone {
    var onSound: ([Float]) -> Void = { _ in }
    var onDisconnect: () -> Void = {}

    static let samplesPerBuffer = PieceCutter.sampleRate / 20
    private static let bufferCount = 3

    /// The microphone in use, as macOS calls it.
    private(set) var name = "The microphone"

    private let preferredDevice: String?
    private var usesPreferredDevice = false
    private var queue: AudioQueueRef?
    private var isStopped = false

    /// Uses the microphone that macOS has selected when the preferred one isn’t connected.
    init(preferring device: String?) {
        preferredDevice = device
    }

    func start() throws {
        guard Self.isConnected else { throw Failure("No microphone is connected.") }
        if let queue { AudioQueueDispose(queue, true) }
        isStopped = false
        let context = Unmanaged.passUnretained(self).toOpaque()
        let bytesPerSample = UInt32(MemoryLayout<Float>.size)
        var format = AudioStreamBasicDescription(
            mSampleRate: Double(PieceCutter.sampleRate), mFormatID: kAudioFormatLinearPCM,
            mFormatFlags: kAudioFormatFlagIsFloat | kAudioFormatFlagIsPacked,
            mBytesPerPacket: bytesPerSample, mFramesPerPacket: 1, mBytesPerFrame: bytesPerSample,
            mChannelsPerFrame: 1, mBitsPerChannel: bytesPerSample * 8, mReserved: 0
        )
        try check(AudioQueueNewInput(&format, receiveSound, context, nil, nil, 0, &queue))
        guard let queue else { return }
        usesPreferredDevice = false
        let isPreferred = try choosePreferredDevice(for: queue)

        for _ in 0..<Self.bufferCount {
            var buffer: AudioQueueBufferRef?
            try check(AudioQueueAllocateBuffer(queue, UInt32(Self.samplesPerBuffer) * bytesPerSample, &buffer))
            if let buffer { try check(AudioQueueEnqueueBuffer(queue, buffer, 0, nil)) }
        }
        try check(AudioQueueAddPropertyListener(queue, kAudioQueueProperty_IsRunning, noticeStop, context))
        try check(AudioQueueStart(queue, nil))
        usesPreferredDevice = isPreferred
    }

    /// Whether the microphone that the user chose is back after another one took over.
    var shouldReturnToPreferred: Bool {
        !usesPreferredDevice && preferredDevice != nil && InputDevice.all.contains { $0.id == preferredDevice }
    }

    /// Returns whether the preferred microphone is connected.
    private func choosePreferredDevice(for queue: AudioQueueRef) throws -> Bool {
        let device = InputDevice.all.first { $0.id == preferredDevice }
        name = device?.name ?? Self.defaultDeviceName
        guard let preferredDevice, device != nil else { return false }
        try withUnsafePointer(to: preferredDevice as CFString) { id in
            let size = UInt32(MemoryLayout<CFString>.size)
            try check(AudioQueueSetProperty(queue, kAudioQueueProperty_CurrentDevice, id, size))
        }
        return true
    }

    func stop() {
        isStopped = true
        guard let queue else { return }
        AudioQueueStop(queue, true)
    }

    fileprivate func queueStopped() {
        guard !isStopped else { return }
        isStopped = true
        onDisconnect()
    }

    private func check(_ status: OSStatus) throws {
        guard status == noErr else { throw Failure("The microphone didn’t start (error \(status)).") }
    }

    private static var defaultDeviceName: String {
        AudioObjectID.system.value(kAudioHardwarePropertyDefaultInputDevice, or: AudioObjectID(kAudioObjectUnknown))?
            .text(kAudioObjectPropertyName) ?? "The microphone"
    }

    private static var isConnected: Bool {
        let device = AudioObjectID.system.value(kAudioHardwarePropertyDefaultInputDevice, or: AudioObjectID(kAudioObjectUnknown))
        return device != nil && device != kAudioObjectUnknown
    }
}

private func receiveSound(
    context: UnsafeMutableRawPointer?, queue: AudioQueueRef, buffer: AudioQueueBufferRef,
    _: UnsafePointer<AudioTimeStamp>, _: UInt32, _: UnsafePointer<AudioStreamPacketDescription>?
) {
    guard let context else { return }
    let microphone = Unmanaged<Microphone>.fromOpaque(context).takeUnretainedValue()
    let count = Int(buffer.pointee.mAudioDataByteSize) / MemoryLayout<Float>.size
    let samples = Array(UnsafeBufferPointer(
        start: buffer.pointee.mAudioData.assumingMemoryBound(to: Float.self), count: count
    ))
    AudioQueueEnqueueBuffer(queue, buffer, 0, nil)
    DispatchQueue.main.async { microphone.onSound(samples) }
}

private func noticeStop(context: UnsafeMutableRawPointer?, queue: AudioQueueRef, property: AudioQueuePropertyID) {
    guard let context else { return }
    let microphone = Unmanaged<Microphone>.fromOpaque(context).takeUnretainedValue()
    var isRunning: UInt32 = 0
    var size = UInt32(MemoryLayout<UInt32>.size)
    guard AudioQueueGetProperty(queue, property, &isRunning, &size) == noErr, isRunning == 0 else { return }
    DispatchQueue.main.async { microphone.queueStopped() }
}
