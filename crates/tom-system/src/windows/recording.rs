//! Records a microphone, or what the speakers play, with the sound system of Windows.

use std::slice;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::{Duration, Instant};

use tom_core::Failure;
use tom_core::piece_cutter::SAMPLE_RATE;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
    AUDCLNT_STREAMFLAGS_LOOPBACK, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, DEVICE_STATE_ACTIVE, EDataFlow,
    IAudioCaptureClient, IAudioClient, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, WAVEFORMATEX, eCapture,
    eConsole, eRender,
};
use windows::Win32::Media::Multimedia::WAVE_FORMAT_IEEE_FLOAT;
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, STGM_READ,
};
use windows::core::{PWSTR, Result};

use super::wide::Wide;
use crate::sound::{InputDevice, SoundEvent};

const BYTES_PER_SAMPLE: u16 = size_of::<f32>() as u16;
/// Windows counts in units of 100 nanoseconds.
const BUFFER: i64 = 2_000_000;
const TIME_BETWEEN_READS: Duration = Duration::from_millis(20);
const TIME_BETWEEN_LOOKS: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Microphone,
    /// Everything the computer plays.
    Speakers,
}

impl Source {
    fn flow(self) -> EDataFlow {
        if self == Self::Microphone { eCapture } else { eRender }
    }
}

/// Dropping it stops the recording.
pub struct Recording {
    /// The name of the device.
    pub name: String,
    pub is_preferred: bool,
    is_stopped: Arc<AtomicBool>,
}

impl Drop for Recording {
    fn drop(&mut self) {
        self.is_stopped.store(true, Ordering::Relaxed);
    }
}

/// Uses the device that Windows has selected when the preferred one isn't connected. Reports from another thread, as 16 kHz
/// mono sound.
pub fn start(
    source: Source,
    preferred: Option<&str>,
    on_event: impl Fn(SoundEvent) + Send + Sync + 'static,
) -> std::result::Result<Recording, Failure> {
    let is_stopped = Arc::new(AtomicBool::new(false));
    let (sender, started) = mpsc::channel();
    let (preferred, is_over) = (preferred.map(str::to_owned), Arc::clone(&is_stopped));
    thread::spawn(move || {
        if let Err(error) = record(source, preferred.as_deref(), &is_over, &sender, &on_event) {
            // Before the start, nobody listens to events yet.
            if sender.send(Err(error)).is_err() && !is_over.load(Ordering::Relaxed) {
                on_event(SoundEvent::Interrupted);
            }
        }
    });
    let (name, is_preferred) = started.recv().ok().and_then(Result::ok).ok_or_else(|| missing(source))?;
    Ok(Recording { name, is_preferred, is_stopped })
}

pub fn missing(source: Source) -> Failure {
    Failure::new(match source {
        Source::Microphone if has_devices(source) => "The microphone didn’t start. Another app may be using it.",
        Source::Microphone => "No microphone is connected.",
        Source::Speakers => "Tom can’t record the sound of other apps.",
    })
}

type Started = Sender<Result<(String, bool)>>;

fn record(
    source: Source,
    preferred: Option<&str>,
    is_over: &AtomicBool,
    started: &Started,
    on_event: &impl Fn(SoundEvent),
) -> Result<()> {
    let devices = Devices::new()?;
    let chosen = preferred.and_then(|id| devices.with_id(id));
    let is_preferred = chosen.is_some();
    let device = chosen.map_or_else(|| devices.usual(source), Ok)?;
    // SAFETY: the client belongs to this thread.
    let client: IAudioClient = unsafe { device.Activate(CLSCTX_ALL, None)? };
    let reader = open(&client, source)?;
    // SAFETY: as above.
    unsafe { client.Start()? };
    if started.send(Ok((name(&device).unwrap_or_default(), is_preferred))).is_err() {
        return Ok(());
    }
    let id = id(&device)?;
    let mut next_look = Instant::now() + TIME_BETWEEN_LOOKS;
    while !is_over.load(Ordering::Relaxed) {
        thread::sleep(TIME_BETWEEN_READS);
        let sound = read(&reader)?;
        if !sound.is_empty() {
            on_event(SoundEvent::Sound(sound));
        }
        if !is_preferred && Instant::now() >= next_look {
            next_look += TIME_BETWEEN_LOOKS;
            // The user has chosen another one, or plugged in a headset.
            if devices.usual(source).and_then(|usual| self::id(&usual)).is_ok_and(|usual| usual != id) {
                on_event(SoundEvent::Interrupted);
                break;
            }
        }
    }
    // SAFETY: as above.
    unsafe { client.Stop() }
}

/// Windows turns the sound of every device into the kind that the models need.
fn open(client: &IAudioClient, source: Source) -> Result<IAudioCaptureClient> {
    let format = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_IEEE_FLOAT as u16,
        nChannels: 1,
        nSamplesPerSec: SAMPLE_RATE as u32,
        nAvgBytesPerSec: SAMPLE_RATE as u32 * u32::from(BYTES_PER_SAMPLE),
        nBlockAlign: BYTES_PER_SAMPLE,
        wBitsPerSample: BYTES_PER_SAMPLE * 8,
        cbSize: 0,
    };
    let mut flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
    if source == Source::Speakers {
        flags |= AUDCLNT_STREAMFLAGS_LOOPBACK;
    }
    // SAFETY: the format lives during the call.
    unsafe {
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, BUFFER, 0, &raw const format, None)?;
        client.GetService()
    }
}

/// Everything that has arrived since the last time.
fn read(reader: &IAudioCaptureClient) -> Result<Vec<f32>> {
    let mut sound = Vec::new();
    // SAFETY: Windows gives a pointer to as many samples as it says, which stays valid until they are released.
    unsafe {
        while reader.GetNextPacketSize()? > 0 {
            let (mut data, mut count, mut flags) = (std::ptr::null_mut(), 0, 0);
            reader.GetBuffer(&raw mut data, &raw mut count, &raw mut flags, None, None)?;
            if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 == 0 && !data.is_null() {
                #[expect(clippy::cast_ptr_alignment, reason = "the buffer is made for samples of this format")]
                sound.extend_from_slice(slice::from_raw_parts(data.cast::<f32>(), count as usize));
            } else {
                sound.resize(sound.len() + count as usize, 0.0);
            }
            reader.ReleaseBuffer(count)?;
        }
    }
    Ok(sound)
}

// MARK: - Devices

pub struct Devices(pub IMMDeviceEnumerator);

impl Devices {
    pub fn new() -> Result<Self> {
        // SAFETY: each thread may say this more than once.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            Ok(Self(CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?))
        }
    }

    pub fn usual(&self, source: Source) -> Result<IMMDevice> {
        // SAFETY: the call has no preconditions.
        unsafe { self.0.GetDefaultAudioEndpoint(source.flow(), eConsole) }
    }

    fn with_id(&self, id: &str) -> Option<IMMDevice> {
        let id = Wide::new(id);
        // SAFETY: the text lives during the call.
        let device = unsafe { self.0.GetDevice(id.pointer()) }.ok()?;
        // SAFETY: the call has no preconditions.
        let state = unsafe { device.GetState() }.ok()?;
        (state == DEVICE_STATE_ACTIVE).then_some(device)
    }

    pub fn all(&self, source: Source) -> Result<Vec<IMMDevice>> {
        // SAFETY: the numbers stay below the count.
        unsafe {
            let devices = self.0.EnumAudioEndpoints(source.flow(), DEVICE_STATE_ACTIVE)?;
            (0..devices.GetCount()?).map(|index| devices.Item(index)).collect()
        }
    }
}

fn has_devices(source: Source) -> bool {
    Devices::new().and_then(|devices| devices.all(source)).is_ok_and(|devices| !devices.is_empty())
}

pub fn microphones() -> Vec<InputDevice> {
    // The caller's thread may have a window, which needs another kind of COM than the devices.
    thread::spawn(|| {
        let devices = Devices::new().and_then(|devices| devices.all(Source::Microphone)).unwrap_or_default();
        let known = devices.iter().map(|device| Ok(InputDevice { id: id(device)?, name: name(device)? }));
        known.filter_map(Result::ok).collect()
    })
    .join()
    .unwrap_or_default()
}

pub fn id(device: &IMMDevice) -> Result<String> {
    // SAFETY: the text has to be freed by the caller.
    unsafe { taken(device.GetId()?) }
}

fn name(device: &IMMDevice) -> Result<String> {
    property(device, &PKEY_Device_FriendlyName)
}

pub fn property(device: &IMMDevice, key: &PROPERTYKEY) -> Result<String> {
    // SAFETY: the call has no preconditions.
    let value = unsafe { device.OpenPropertyStore(STGM_READ)?.GetValue(key)? };
    Ok(value.to_string())
}

/// Copies a text of Windows, and frees it.
unsafe fn taken(text: PWSTR) -> Result<String> {
    // SAFETY: the caller has just got the text from Windows.
    unsafe {
        let copy = text.to_string();
        CoTaskMemFree(Some(text.0.cast()));
        copy.map_err(Into::into)
    }
}
