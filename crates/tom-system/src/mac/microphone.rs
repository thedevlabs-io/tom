use std::ffi::c_void;
use std::mem;
use std::ptr::{self, NonNull};
use std::slice;
use std::sync::atomic::{AtomicBool, Ordering};

use block2::RcBlock;
use objc2::runtime::Bool;
use objc2_audio_toolbox::{
    AudioQueueAddPropertyListener, AudioQueueAllocateBuffer, AudioQueueBufferRef, AudioQueueDispose,
    AudioQueueEnqueueBuffer, AudioQueueGetProperty, AudioQueueNewInput, AudioQueuePropertyID, AudioQueueRef,
    AudioQueueSetProperty, AudioQueueStart, AudioQueueStop, kAudioQueueProperty_CurrentDevice,
    kAudioQueueProperty_IsRunning,
};
use objc2_avf_audio::{AVAudioApplication, AVAudioApplicationRecordPermission};
use objc2_core_audio::{
    AudioObjectID, kAudioDevicePropertyDeviceUID, kAudioDevicePropertyStreams,
    kAudioHardwarePropertyDefaultInputDevice, kAudioHardwarePropertyDevices, kAudioObjectPropertyName,
    kAudioObjectPropertyScopeInput, kAudioObjectUnknown,
};
use objc2_core_audio_types::{
    AudioStreamBasicDescription, AudioStreamPacketDescription, AudioTimeStamp, kAudioFormatFlagIsFloat,
    kAudioFormatFlagIsPacked, kAudioFormatLinearPCM,
};
use objc2_core_foundation::CFString;
use tom_core::Failure;
use tom_core::piece_cutter::SAMPLE_RATE;

use super::audio_object::{self, SYSTEM, objects, text, value};
use crate::permissions::Permission;
use crate::sound::{InputDevice, SoundEvent};

const SAMPLES_PER_BUFFER: u32 = SAMPLE_RATE as u32 / 20;
const BYTES_PER_SAMPLE: u32 = mem::size_of::<f32>() as u32;
const BUFFERS: usize = 3;

/// A microphone that is being recorded, as 16 kHz mono sound. Dropping it stops the recording.
pub struct Microphone {
    pub name: String,
    /// Whether it is the one that the user chose.
    pub is_preferred: bool,
    queue: AudioQueueRef,
    listener: Box<Listener>,
}

struct Listener {
    on_event: Box<dyn Fn(SoundEvent) + Send + Sync>,
    is_stopped: AtomicBool,
}

impl Microphone {
    /// Uses the microphone that macOS has selected when the preferred one isn’t connected. Reports from another thread.
    pub fn start(
        preferred: Option<&str>,
        on_event: impl Fn(SoundEvent) + Send + Sync + 'static,
    ) -> Result<Self, Failure> {
        let usual = default_device().ok_or_else(|| Failure::new("No microphone is connected."))?;
        let listener = Box::new(Listener { on_event: Box::new(on_event), is_stopped: AtomicBool::new(false) });
        let context = ptr::from_ref(&*listener).cast_mut().cast::<c_void>();
        let mut queue: AudioQueueRef = ptr::null_mut();
        let mut format = recorded_format();
        // SAFETY: the listener lives longer than the queue, which `drop` stops first.
        check(unsafe {
            AudioQueueNewInput(
                NonNull::from(&mut format),
                Some(receive_sound),
                context,
                None,
                None,
                0,
                NonNull::from(&mut queue),
            )
        })?;
        let mut microphone = Self { name: usual, is_preferred: false, queue, listener };
        microphone.choose(preferred)?;
        microphone.begin(context)?;
        Ok(microphone)
    }

    fn choose(&mut self, preferred: Option<&str>) -> Result<(), Failure> {
        let device = input_devices().into_iter().find(|device| Some(device.id.as_str()) == preferred);
        let Some(device) = device else { return Ok(()) };
        let id = CFString::from_str(&device.id);
        let id: *const CFString = &raw const *id;
        // SAFETY: the property is a CFString, and `id` lives until the call returns.
        check(unsafe {
            AudioQueueSetProperty(
                self.queue,
                kAudioQueueProperty_CurrentDevice,
                NonNull::from(&id).cast(),
                mem::size_of::<*const CFString>() as u32,
            )
        })?;
        self.name = device.name;
        self.is_preferred = true;
        Ok(())
    }

    fn begin(&self, context: *mut c_void) -> Result<(), Failure> {
        for _ in 0..BUFFERS {
            let mut buffer: AudioQueueBufferRef = ptr::null_mut();
            // SAFETY: the queue exists, and it owns its buffers.
            unsafe {
                let size = SAMPLES_PER_BUFFER * BYTES_PER_SAMPLE;
                check(AudioQueueAllocateBuffer(self.queue, size, NonNull::from(&mut buffer)))?;
                check(AudioQueueEnqueueBuffer(self.queue, buffer, 0, ptr::null()))?;
            }
        }
        // SAFETY: as above; the context is this microphone's listener.
        unsafe {
            check(AudioQueueAddPropertyListener(
                self.queue,
                kAudioQueueProperty_IsRunning,
                Some(notice_stop),
                context,
            ))?;
            check(AudioQueueStart(self.queue, ptr::null()))
        }
    }
}

impl Drop for Microphone {
    fn drop(&mut self) {
        self.listener.is_stopped.store(true, Ordering::Relaxed);
        // SAFETY: after both calls, the queue doesn't use the listener any more.
        unsafe {
            AudioQueueStop(self.queue, true);
            AudioQueueDispose(self.queue, true);
        }
    }
}

// SAFETY: a queue may be used from any thread.
unsafe impl Send for Microphone {}

fn recorded_format() -> AudioStreamBasicDescription {
    AudioStreamBasicDescription {
        mSampleRate: SAMPLE_RATE as f64,
        mFormatID: kAudioFormatLinearPCM,
        mFormatFlags: kAudioFormatFlagIsFloat | kAudioFormatFlagIsPacked,
        mBytesPerPacket: BYTES_PER_SAMPLE,
        mFramesPerPacket: 1,
        mBytesPerFrame: BYTES_PER_SAMPLE,
        mChannelsPerFrame: 1,
        mBitsPerChannel: BYTES_PER_SAMPLE * 8,
        mReserved: 0,
    }
}

/// Called by the queue on a thread of its own.
unsafe extern "C-unwind" fn receive_sound(
    context: *mut c_void,
    queue: AudioQueueRef,
    buffer: AudioQueueBufferRef,
    _: NonNull<AudioTimeStamp>,
    _: u32,
    _: *const AudioStreamPacketDescription,
) {
    // SAFETY: the context is a listener that outlives the queue, and the buffer holds whole samples.
    let (listener, sound) = unsafe {
        let count = (*buffer).mAudioDataByteSize / BYTES_PER_SAMPLE;
        let samples = slice::from_raw_parts((*buffer).mAudioData.as_ptr().cast::<f32>(), count as usize);
        (&*context.cast::<Listener>(), samples.to_vec())
    };
    // SAFETY: the buffer belongs to this queue, which may fill it again now.
    unsafe { AudioQueueEnqueueBuffer(queue, buffer, 0, ptr::null()) };
    if !sound.is_empty() {
        (listener.on_event)(SoundEvent::Sound(sound));
    }
}

/// The queue stops by itself when its microphone is unplugged.
unsafe extern "C-unwind" fn notice_stop(context: *mut c_void, queue: AudioQueueRef, property: AudioQueuePropertyID) {
    let (mut is_running, mut size) = (0_u32, mem::size_of::<u32>() as u32);
    // SAFETY: the property is a u32.
    let status = unsafe {
        AudioQueueGetProperty(queue, property, NonNull::from(&mut is_running).cast(), NonNull::from(&mut size))
    };
    // SAFETY: the context is a listener that outlives the queue.
    let listener = unsafe { &*context.cast::<Listener>() };
    if status == 0 && is_running == 0 && !listener.is_stopped.swap(true, Ordering::Relaxed) {
        (listener.on_event)(SoundEvent::Interrupted);
    }
}

fn check(status: i32) -> Result<(), Failure> {
    if status == 0 { Ok(()) } else { Err(Failure(format!("The microphone didn’t start (error {status})."))) }
}

/// The name of the microphone that macOS has selected.
fn default_device() -> Option<String> {
    let device = value(SYSTEM, kAudioHardwarePropertyDefaultInputDevice, kAudioObjectUnknown)?;
    let name = || text(device, kAudioObjectPropertyName).unwrap_or_else(|| "The microphone".to_owned());
    (device != kAudioObjectUnknown).then(name)
}

pub fn input_devices() -> Vec<InputDevice> {
    let devices = objects(SYSTEM, kAudioHardwarePropertyDevices).into_iter().filter(|&device| has_input(device));
    let described = devices.filter_map(|device| {
        let id = text(device, kAudioDevicePropertyDeviceUID)?;
        Some(InputDevice { id, name: text(device, kAudioObjectPropertyName)? })
    });
    described.collect()
}

fn has_input(device: AudioObjectID) -> bool {
    audio_object::size(device, &audio_object::address(kAudioDevicePropertyStreams, kAudioObjectPropertyScopeInput)) > 0
}

/// What macOS told this process when it started. It may be out of date.
pub fn permission() -> Permission {
    // SAFETY: these calls have no preconditions.
    match unsafe { AVAudioApplication::sharedInstance().recordPermission() } {
        AVAudioApplicationRecordPermission::Granted => Permission::Allowed,
        AVAudioApplicationRecordPermission::Undetermined => Permission::NotAsked,
        _ => Permission::Refused,
    }
}

/// Shows the question of macOS. Answers from another thread whether Tom may use the microphone.
pub fn ask(on_answer: impl Fn(bool) + Send + 'static) {
    let block = RcBlock::new(move |is_allowed: Bool| on_answer(is_allowed.as_bool()));
    // SAFETY: the block may be called from any thread.
    unsafe { AVAudioApplication::requestRecordPermissionWithCompletionHandler(&block) };
}
