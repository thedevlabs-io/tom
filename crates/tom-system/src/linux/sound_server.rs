//! Talks to PulseAudio, or to PipeWire, which speaks the same language.

use std::ffi::CString;
use std::fs;
use std::io::{self, BufRead, BufReader, ErrorKind, IoSlice, Read, Write};
use std::mem::MaybeUninit;
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use pulseaudio::protocol::{
    self, AuthParams, AuthReply, ChannelMap, Command, CommandReply, CreatePlaybackStreamReply, CreateRecordStreamReply,
    PlaybackStreamParams, Prop, Props, ProtocolError, RecordStreamParams, SampleFormat, SampleSpec, SetClientNameReply,
    stream::BufferAttr, stream::StreamFlags,
};
use rustix::net::{self, SendAncillaryBuffer, SendAncillaryMessage, SendFlags, UCred};
use rustix::process;
use tom_core::Failure;
use tom_core::piece_cutter::SAMPLE_RATE;

use crate::sound::{SoundEvent, TIME_BETWEEN_LOOKS, no_speakers, sixteen_bits};

const BYTES_PER_SAMPLE: usize = size_of::<f32>();
/// 50 milliseconds.
const BYTES_AT_ONCE: u32 = (SAMPLE_RATE / 20 * BYTES_PER_SAMPLE) as u32;
/// Sound goes to the server in pieces of this many bytes.
const PIECE: usize = 1 << 16;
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
        let missing = || Failure::new("Tom can’t find PulseAudio or PipeWire, which it needs for sound.");
        // Codex starts Tom without the variables that lead there.
        let path = pulseaudio::socket_path_from_env().unwrap_or_else(usual_socket);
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

    /// Returns when the sound server has played everything, or as soon as `must_stop` says so.
    pub fn play(mut self, samples: &[f32], sample_rate: u32, must_stop: impl Fn() -> bool) -> Result<(), Failure> {
        let sound: Vec<u8> = samples.iter().flat_map(|&sample| sixteen_bits(sample)).collect();
        // There is room for the whole sound at the server, so nobody has to bring more of it in time.
        let whole = BufferAttr { max_length: u32::MAX, target_length: sound.len() as u32, ..BufferAttr::default() };
        let stream = self.ask::<CreatePlaybackStreamReply>(&Command::CreatePlaybackStream(PlaybackStreamParams {
            sample_spec: SampleSpec { format: SampleFormat::S16Le, channels: 1, sample_rate },
            channel_map: ChannelMap::mono(),
            buffer_attr: whole,
            ..PlaybackStreamParams::default()
        }));
        let channel = stream.map_err(|_| no_speakers())?.channel;
        for piece in sound.chunks(PIECE) {
            protocol::write_memblock(self.socket.get_mut(), channel, piece, 0).map_err(failure)?;
        }
        // The server answers this at the end of the sound.
        self.last_request += 1;
        let request = Command::DrainPlaybackStream(channel);
        protocol::write_command_message(self.socket.get_mut(), self.last_request, &request, self.version)
            .map_err(failure)?;
        while !must_stop() {
            match self.next_message().map_err(failure)? {
                Some((request, Command::Reply)) if request == self.last_request => break,
                Some((_, Command::Error(_) | Command::PlaybackStreamKilled(_))) => return Err(no_speakers()),
                _ => {}
            }
        }
        // What is left of the sound ends with the connection.
        Ok(())
    }

    /// Waits only for a moment. Messages that Tom doesn't know count as none.
    fn next_message(&mut self) -> Result<Option<(u32, Command)>, ProtocolError> {
        self.socket.get_ref().set_read_timeout(Some(TIME_BETWEEN_LOOKS))?;
        let arrived = match self.socket.fill_buf() {
            Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => return Ok(None),
            arrived => arrived?,
        };
        if arrived.is_empty() {
            return Err(io::Error::from(ErrorKind::UnexpectedEof).into());
        }
        // The rest of a message follows at once.
        self.socket.get_ref().set_read_timeout(None)?;
        let next = protocol::read_descriptor(&mut self.socket)?;
        let mut content = vec![0; next.length as usize];
        self.socket.read_exact(&mut content)?;
        Ok(Command::read_tag_prefixed(&mut content.as_slice(), self.version).ok())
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

fn usual_socket() -> PathBuf {
    PathBuf::from(format!("/run/user/{}/pulse/native", process::getuid()))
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
