use std::ptr::{self, NonNull};
use std::slice;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::AllocAnyThread;
use objc2::rc::{Retained, autoreleasepool};
use objc2_avf_audio::{AVAudioBuffer, AVAudioConverter, AVAudioConverterInputStatus, AVAudioFormat, AVAudioPCMBuffer};
use objc2_core_audio::{
    AudioDeviceCreateIOProcIDWithBlock, AudioDeviceDestroyIOProcID, AudioDeviceIOProcID, AudioDeviceStart,
    AudioDeviceStop, AudioHardwareCreateAggregateDevice, AudioHardwareCreateProcessTap,
    AudioHardwareDestroyAggregateDevice, AudioHardwareDestroyProcessTap, AudioObjectAddPropertyListenerBlock,
    AudioObjectID, AudioObjectPropertyAddress, AudioObjectPropertySelector, AudioObjectRemovePropertyListenerBlock,
    CATapDescription, kAudioAggregateDeviceIsPrivateKey, kAudioAggregateDeviceNameKey,
    kAudioAggregateDeviceTapAutoStartKey, kAudioAggregateDeviceTapListKey, kAudioAggregateDeviceUIDKey,
    kAudioHardwarePropertyDefaultOutputDevice, kAudioObjectPropertyScopeGlobal, kAudioObjectUnknown,
    kAudioSubTapDriftCompensationKey, kAudioSubTapUIDKey, kAudioTapPropertyFormat,
};
use objc2_core_audio_types::{AudioBufferList, AudioStreamBasicDescription, AudioTimeStamp};
use objc2_core_foundation::CFDictionary;
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSObject, NSString, NSUUID};
use tom_core::Failure;
use tom_core::piece_cutter::SAMPLE_RATE;

use super::audio_object::{SYSTEM, address, value};
use crate::sound::SoundEvent;

type OnEvent = Arc<dyn Fn(SoundEvent) + Send + Sync>;
type Changed = RcBlock<dyn Fn(u32, NonNull<AudioObjectPropertyAddress>)>;

/// Everything the Mac plays, being recorded as 16 kHz mono sound. macOS sends silence while it doesn't allow Tom to hear
/// other apps. Dropping it stops the recording.
pub struct SystemSound {
    _stop: Sender<()>,
}

impl SystemSound {
    /// Reports from other threads. Core Audio may wait for an app to play something before it starts, so this doesn't.
    pub fn start(on_event: impl Fn(SoundEvent) + Send + Sync + 'static) -> Self {
        let (stop, stopped) = mpsc::channel();
        thread::spawn(move || record(&(Arc::new(on_event) as OnEvent), &stopped));
        Self { _stop: stop }
    }
}

fn record(on_event: &OnEvent, stopped: &Receiver<()>) {
    let mut recording = Recording::default();
    match autoreleasepool(|_| recording.open(on_event)) {
        // It ends when the other side is dropped.
        Ok(()) => drop(stopped.recv()),
        Err(failure) => on_event(SoundEvent::Failed(failure.0)),
    }
}

#[derive(Default)]
struct Recording {
    tap: AudioObjectID,
    device: AudioObjectID,
    callback: AudioDeviceIOProcID,
    /// Headphones can change the format while they play, for example when their microphone opens. When they connect or
    /// disconnect, the Mac plays somewhere else, and the recording would go silent.
    watched: Vec<(AudioObjectID, AudioObjectPropertySelector, Changed)>,
}

impl Recording {
    fn open(&mut self, on_event: &OnEvent) -> Result<(), Failure> {
        let description = tap_description();
        // SAFETY: both pointers are valid.
        check(unsafe { AudioHardwareCreateProcessTap(Some(&description), &raw mut self.tap) })?;
        let converter = Converter::new(self.tap)?;
        self.watch(self.tap, kAudioTapPropertyFormat, on_event);
        self.watch(SYSTEM, kAudioHardwarePropertyDefaultOutputDevice, on_event);

        // SAFETY: the description has a UUID from the start.
        let settings = device_settings(&unsafe { description.UUID() }.UUIDString());
        let settings = ptr::from_ref(&*settings).cast::<CFDictionary>();
        // SAFETY: an NSDictionary is a CFDictionary, and this one has the keys and values that Core Audio describes.
        check(unsafe { AudioHardwareCreateAggregateDevice(&*settings, NonNull::from(&mut self.device)) })?;
        self.play(converter, on_event)
    }

    fn play(&mut self, converter: Converter, on_event: &OnEvent) -> Result<(), Failure> {
        let on_event = Arc::clone(on_event);
        let block = RcBlock::new(
            move |_: NonNull<AudioTimeStamp>,
                  input: NonNull<AudioBufferList>,
                  _: NonNull<AudioTimeStamp>,
                  _: NonNull<AudioBufferList>,
                  _: NonNull<AudioTimeStamp>| {
                let sound = autoreleasepool(|_| converter.convert(input)).unwrap_or_default();
                if !sound.is_empty() {
                    on_event(SoundEvent::Sound(sound));
                }
            },
        );
        let queue = DispatchQueue::new("system sound", None);
        // SAFETY: Core Audio copies the block, and it only comes from this one queue.
        unsafe {
            let block = RcBlock::as_ptr(&block);
            check(AudioDeviceCreateIOProcIDWithBlock(
                NonNull::from(&mut self.callback),
                self.device,
                Some(&queue),
                block,
            ))?;
            check(AudioDeviceStart(self.device, self.callback))
        }
    }

    fn watch(&mut self, object: AudioObjectID, property: AudioObjectPropertySelector, on_event: &OnEvent) {
        let on_event = Arc::clone(on_event);
        let changed: Changed = RcBlock::new(move |_, _| on_event(SoundEvent::Interrupted));
        let address = address(property, kAudioObjectPropertyScopeGlobal);
        // SAFETY: the pointers are valid, and Core Audio copies the block.
        unsafe {
            AudioObjectAddPropertyListenerBlock(object, NonNull::from(&address), None, RcBlock::as_ptr(&changed));
        }
        self.watched.push((object, property, changed));
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        // SAFETY: each object was created by `open`, and is taken down once, in the opposite order.
        unsafe {
            for (object, property, changed) in &self.watched {
                let address = address(*property, kAudioObjectPropertyScopeGlobal);
                AudioObjectRemovePropertyListenerBlock(
                    *object,
                    NonNull::from(&address),
                    None,
                    RcBlock::as_ptr(changed),
                );
            }
            if self.callback.is_some() {
                AudioDeviceStop(self.device, self.callback);
                AudioDeviceDestroyIOProcID(self.device, self.callback);
            }
            if self.device != kAudioObjectUnknown {
                AudioHardwareDestroyAggregateDevice(self.device);
            }
            if self.tap != kAudioObjectUnknown {
                AudioHardwareDestroyProcessTap(self.tap);
            }
        }
    }
}

fn tap_description() -> Retained<CATapDescription> {
    // SAFETY: the list holds no processes, so all of them are recorded.
    unsafe {
        let description = CATapDescription::initMonoGlobalTapButExcludeProcesses(
            CATapDescription::alloc(),
            &NSArray::<NSNumber>::new(),
        );
        description.setName(&NSString::from_str("Tom"));
        description.setPrivate(true);
        description
    }
}

fn device_settings(tap: &NSString) -> Retained<NSDictionary<NSString, NSObject>> {
    let yes = || Retained::into_super(Retained::into_super(NSNumber::new_bool(true)));
    let text = |text: &NSString| Retained::into_super(NSString::from_str(&text.to_string()));
    let tap = dictionary(&[(kAudioSubTapUIDKey, text(tap)), (kAudioSubTapDriftCompensationKey, yes())]);
    dictionary(&[
        (kAudioAggregateDeviceNameKey, text(&NSString::from_str("Tom"))),
        (kAudioAggregateDeviceUIDKey, text(&NSUUID::new().UUIDString())),
        (kAudioAggregateDeviceIsPrivateKey, yes()),
        (kAudioAggregateDeviceTapAutoStartKey, yes()),
        (kAudioAggregateDeviceTapListKey, Retained::into_super(NSArray::from_retained_slice(&[tap]))),
    ])
}

fn dictionary(entries: &[(&std::ffi::CStr, Retained<NSObject>)]) -> Retained<NSDictionary<NSString, NSObject>> {
    let keys: Vec<_> = entries.iter().map(|(key, _)| NSString::from_str(&key.to_string_lossy())).collect();
    let keys: Vec<&NSString> = keys.iter().map(|key| &**key).collect();
    let values: Vec<_> = entries.iter().map(|(_, value)| value.clone()).collect();
    NSDictionary::from_retained_objects(&keys, &values)
}

fn check(status: i32) -> Result<(), Failure> {
    if status == 0 {
        Ok(())
    } else {
        Err(Failure(format!("Tom can’t record the sound of other apps (error {status}).")))
    }
}

/// Turns what the Mac plays into 16 kHz mono sound.
struct Converter {
    inner: Retained<AVAudioConverter>,
    played: Retained<AVAudioFormat>,
    wanted: Retained<AVAudioFormat>,
}

impl Converter {
    fn new(tap: AudioObjectID) -> Result<Self, Failure> {
        let unusable = || Failure::new("macOS delivers the sound of other apps in a format Tom can’t use.");
        // SAFETY: the description only holds numbers.
        let empty: AudioStreamBasicDescription = unsafe { std::mem::zeroed() };
        let mut format = value(tap, kAudioTapPropertyFormat, empty).ok_or_else(unusable)?;
        // SAFETY: the description comes from Core Audio, and the others only take numbers.
        unsafe {
            let played = AVAudioFormat::initWithStreamDescription(AVAudioFormat::alloc(), NonNull::from(&mut format));
            let wanted =
                AVAudioFormat::initStandardFormatWithSampleRate_channels(AVAudioFormat::alloc(), SAMPLE_RATE as f64, 1);
            let (played, wanted) = played.zip(wanted).ok_or_else(unusable)?;
            let converter = AVAudioConverter::initFromFormat_toFormat(AVAudioConverter::alloc(), &played, &wanted);
            Ok(Self { inner: converter.ok_or_else(unusable)?, played, wanted })
        }
    }

    fn convert(&self, input: NonNull<AudioBufferList>) -> Option<Vec<f32>> {
        // SAFETY: the sound stays where it is until this returns, and the converter only reads it.
        unsafe {
            let played = AVAudioPCMBuffer::initWithPCMFormat_bufferListNoCopy_deallocator(
                AVAudioPCMBuffer::alloc(),
                &self.played,
                input,
                None,
            )?;
            let ratio = self.wanted.sampleRate() / self.played.sampleRate();
            let room = (f64::from(played.frameLength()) * ratio) as u32 + 32;
            let converted =
                AVAudioPCMBuffer::initWithPCMFormat_frameCapacity(AVAudioPCMBuffer::alloc(), &self.wanted, room)?;
            self.fill(&converted, &played);
            let samples = converted.floatChannelData();
            let first = NonNull::new(samples)?.read();
            Some(slice::from_raw_parts(first.as_ptr(), converted.frameLength() as usize).to_vec())
        }
    }

    fn fill(&self, converted: &AVAudioPCMBuffer, played: &Retained<AVAudioPCMBuffer>) {
        let played = std::cell::Cell::new(Some(played.clone()));
        let next = RcBlock::new(move |_: u32, status: NonNull<AVAudioConverterInputStatus>| -> *mut AVAudioBuffer {
            let next = played.take();
            let state = if next.is_some() {
                AVAudioConverterInputStatus::HaveData
            } else {
                AVAudioConverterInputStatus::NoDataNow
            };
            // SAFETY: the converter gives a valid pointer for the answer.
            unsafe { status.write(state) };
            next.map_or(ptr::null_mut(), |sound| Retained::autorelease_ptr(Retained::into_super(sound)))
        });
        // SAFETY: the block lives until the call returns.
        unsafe { self.inner.convertToBuffer_error_withInputFromBlock(converted, None, RcBlock::as_ptr(&next)) };
    }
}

// SAFETY: the converter is only used by the one queue that delivers the sound.
unsafe impl Send for Converter {}
