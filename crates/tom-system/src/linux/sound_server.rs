//! Talks to PulseAudio, or to PipeWire, which speaks the same language.

use std::ffi::CString;
use std::fs;
use std::io::{self, BufReader, IoSlice, Read, Write};
use std::mem::MaybeUninit;
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use pulseaudio::protocol::{
    self, AuthParams, AuthReply, ChannelMap, Command, CommandReply, CreateRecordStreamReply, Prop, Props,
    ProtocolError, RecordStreamParams, SampleFormat, SampleSpec, SetClientNameReply, stream::BufferAttr,
    stream::StreamFlags,
};
use rustix::net::{self, SendAncillaryBuffer, SendAncillaryMessage, SendFlags, UCred};
use rustix::process;
use tom_core::Failure;
use tom_core::piece_cutter::SAMPLE_RATE;

use crate::sound::SoundEvent;

const BYTES_PER_SAMPLE: usize = size_of::<f32>();
/// 50 milliseconds.
const BYTES_AT_ONCE: u32 = (SAMPLE_RATE / 20 * BYTES_PER_SAMPLE) as u32;
/// Programs that show their user need no cookie, but PipeWire insists on one of the right length.
const COOKIE_LENGTH: usize = 256;
/// One that doesn't answer must not keep Tom from stopping.
const LONGEST_ANSWER: Duration = Duration::from_secs(5);
/// The channel of messages. The others carry sound.
const MESSAGES: u32 = u32::MAX;

pub struct Connection {
    socket: BufReader<UnixStream>,
    version: u16,
    last_request: u32,
}

impl Connection {
    pub fn open() -> Result<Self, Failure> {
        let missing = || Failure::new("Tom can’t find PulseAudio or PipeWire, which it needs to hear you.");
        let path = pulseaudio::socket_path_from_env().ok_or_else(missing)?;
        let socket = UnixStream::connect(path).map_err(|_| missing())?;
        socket.set_read_timeout(Some(LONGEST_ANSWER))?;
        socket.set_write_timeout(Some(LONGEST_ANSWER))?;
        let mut connection = Self { socket: BufReader::new(socket), version: protocol::MAX_VERSION, last_request: 0 };
        let mut cookie = pulseaudio::cookie_path_from_env().and_then(|path| fs::read(path).ok()).unwrap_or_default();
        cookie.resize(COOKIE_LENGTH, 0);
        let version = protocol::MAX_VERSION;
        let known: AuthReply = connection.ask(&Command::Auth(AuthParams {
            version,
            supports_shm: false,
            supports_memfd: false,
            cookie,
        }))?;
        connection.version = known.version.min(version);
        let mut properties = Props::new();
        properties.set(Prop::ApplicationName, c"Tom");
        let id = CString::new(std::process::id().to_string()).unwrap_or_default();
        properties.set(Prop::ApplicationProcessId, id);
        connection.ask::<SetClientNameReply>(&Command::SetClientName(properties))?;
        Ok(connection)
    }

    /// Only before a recording starts: later, other messages may come before the answer.
    pub fn ask<Answer: CommandReply>(&mut self, command: &Command) -> Result<Answer, Failure> {
        self.last_request += 1;
        let request = self.last_request;
        let mut message = Vec::new();
        protocol::write_command_message(&mut message, request, command, self.version).map_err(failure)?;
        send(self.socket.get_ref(), &message)?;
        let (_, answer) = protocol::read_reply_message::<Answer>(&mut self.socket, self.version).map_err(failure)?;
        Ok(answer)
    }

    /// Records a source as 16 kHz mono sound until the recording is dropped. Reports from another thread. When the source goes
    /// away, the sound server goes on with another one, or `must_stay` ends the recording.
    pub fn record(
        mut self,
        source: CString,
        must_stay: bool,
        on_event: impl Fn(SoundEvent) + Send + Sync + 'static,
    ) -> Result<Recording, Failure> {
        let _: CreateRecordStreamReply = self.ask(&Command::CreateRecordStream(RecordStreamParams {
            sample_spec: SampleSpec { format: SampleFormat::Float32Le, channels: 1, sample_rate: SAMPLE_RATE as u32 },
            channel_map: ChannelMap::mono(),
            source_name: Some(source),
            buffer_attr: BufferAttr { fragment_size: BYTES_AT_ONCE, max_length: u32::MAX, ..BufferAttr::default() },
            flags: StreamFlags { adjust_latency: true, no_move: must_stay, ..StreamFlags::default() },
            ..RecordStreamParams::default()
        }))?;
        let socket = self.socket.get_ref().try_clone()?;
        // From now on, it only speaks when there is sound.
        socket.set_read_timeout(None)?;
        let is_stopped = Arc::new(AtomicBool::new(false));
        let is_over = Arc::clone(&is_stopped);
        thread::spawn(move || {
            while let Ok(is_going_on) = self.pass_on(&on_event)
                && is_going_on
            {}
            if !is_over.load(Ordering::Relaxed) {
                on_event(SoundEvent::Interrupted);
            }
        });
        Ok(Recording { socket, is_stopped })
    }

    /// Returns whether the recording goes on.
    fn pass_on(&mut self, on_event: &impl Fn(SoundEvent)) -> Result<bool, ProtocolError> {
        let next = protocol::read_descriptor(&mut self.socket)?;
        let mut content = vec![0; next.length as usize];
        self.socket.read_exact(&mut content)?;
        if next.channel != MESSAGES {
            let samples = content.as_chunks::<BYTES_PER_SAMPLE>().0.iter().map(|sample| f32::from_le_bytes(*sample));
            on_event(SoundEvent::Sound(samples.collect()));
            return Ok(true);
        }
        let message = Command::read_tag_prefixed(&mut content.as_slice(), self.version);
        // Tom doesn't know every message, and most of them don't matter here.
        Ok(!matches!(message, Ok((_, Command::RecordStreamKilled(_)))))
    }
}

/// Dropping it stops the recording.
pub struct Recording {
    socket: UnixStream,
    is_stopped: Arc<AtomicBool>,
}

impl Drop for Recording {
    fn drop(&mut self) {
        self.is_stopped.store(true, Ordering::Relaxed);
        drop(self.socket.shutdown(Shutdown::Both));
    }
}

/// Sends a message together with the user whose program this is. PulseAudio turns away a program that shows neither that nor
/// the cookie, which an app in a sandbox can't read. Linux adds the user by itself only if the server has asked for it in time.
fn send(mut socket: &UnixStream, message: &[u8]) -> io::Result<()> {
    let user = UCred { pid: process::getpid(), uid: process::getuid(), gid: process::getgid() };
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmCredentials(1))];
    let mut sender = SendAncillaryBuffer::new(&mut space);
    sender.push(SendAncillaryMessage::ScmCredentials(user));
    let sent = net::sendmsg(socket, &[IoSlice::new(message)], &mut sender, SendFlags::NOSIGNAL)?;
    socket.write_all(&message[sent..])
}

#[expect(clippy::needless_pass_by_value, reason = "map_err passes it like this")]
fn failure(error: ProtocolError) -> Failure {
    Failure(format!("The sound server refused this: {error}"))
}
