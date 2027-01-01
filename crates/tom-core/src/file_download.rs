use std::fs::{self, File};
use std::io::{self, ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, SyncSender};
use std::thread;
use std::time::Duration;

use ureq::Agent;

use crate::failure::Failure;

const LONGEST_WAIT_FOR_SERVER: Duration = Duration::from_secs(30);
/// Parts of a file that may wait to be written.
const PARTS_IN_MEMORY: usize = 8;

/// A file of a known size, and where to put what has arrived of it.
#[derive(Clone, Debug)]
pub struct Wanted {
    pub source: String,
    pub size: u64,
    /// It stays when the download stops for any reason but `discard`.
    pub part: PathBuf,
}

/// Downloads a file, and continues where an earlier try stopped.
pub struct FileDownload {
    part: PathBuf,
    is_discarded: Arc<AtomicBool>,
}

impl FileDownload {
    /// Calls back from another thread: with the progress from 0 to 1, and once at the end, unless the download is discarded.
    pub fn start(
        wanted: Wanted,
        on_progress: impl Fn(f32) + Send + 'static,
        on_end: impl FnOnce(Result<(), Failure>) + Send + 'static,
    ) -> Self {
        let is_discarded = Arc::new(AtomicBool::new(false));
        let part = wanted.part.clone();
        let is_stopped = Arc::clone(&is_discarded);
        thread::spawn(move || {
            let result = download(&wanted, &is_stopped, &on_progress);
            if !is_stopped.load(Ordering::SeqCst) {
                on_end(result);
            }
        });
        Self { part, is_discarded }
    }

    /// Stops the download and deletes what has arrived. The thread may still wait for the server, and then writes into a file
    /// that has no name any more.
    pub fn discard(self) {
        self.is_discarded.store(true, Ordering::SeqCst);
        drop(fs::remove_file(self.part));
    }
}

/// Returns when the file is complete, and with a failure when it is stopped before.
pub(crate) fn download(wanted: &Wanted, is_stopped: &AtomicBool, on_progress: &impl Fn(f32)) -> Result<(), Failure> {
    // Windows wouldn't let Tom empty a file that is only open for adding to it.
    let mut file = File::options().write(true).create(true).truncate(false).open(&wanted.part).map_err(readable)?;
    if is_stopped.load(Ordering::SeqCst) {
        // It was discarded before the file was there.
        drop(fs::remove_file(&wanted.part));
        return Ok(());
    }
    let received = file.seek(SeekFrom::End(0))?;
    if received >= wanted.size {
        return Ok(());
    }
    let (rest, received) = open(wanted, received, &mut file)?;
    let received = copy(rest, &mut file, received, is_stopped, |received| {
        on_progress((received as f64 / wanted.size as f64).min(1.0) as f32);
    })?;
    if received == wanted.size {
        Ok(())
    } else {
        Err(Failure::new("The download stopped too early. Please try again."))
    }
}

/// Returns a short text, such as the answer to a question.
pub(crate) fn text(address: &str) -> Result<String, Failure> {
    // Otherwise a server could begin to answer and never end.
    let request = agent().get(address).config().timeout_global(Some(LONGEST_WAIT_FOR_SERVER)).build();
    let response = request.call();
    let mut response = response.map_err(|error| Failure(format!("Tom can’t reach the server: {error}")))?;
    if !response.status().is_success() {
        return Err(Failure::new("The server doesn’t answer right now. Please try again later."));
    }
    response.body_mut().read_to_string().map_err(|error| Failure(format!("Tom can’t reach the server: {error}")))
}

/// Asks for the rest of the file. Returns it with the place where it starts.
fn open(wanted: &Wanted, received: u64, file: &mut File) -> Result<(impl Read + Send + use<>, u64), Failure> {
    let mut request = agent().get(&wanted.source);
    if received > 0 {
        request = request.header("Range", format!("bytes={received}-"));
    }
    let response = request.call().map_err(|error| Failure(format!("Tom can’t reach the server: {error}")))?;
    let length = response.body().content_length();
    let start = match response.status().as_u16() {
        206 if [None, Some(wanted.size - received)].contains(&length) => received,
        // This server starts from the beginning again. Without a length, it could be any other page, which must not take the
        // place of what is there.
        200 if length == Some(wanted.size) || length.is_none() && received == 0 => {
            file.set_len(0)?;
            file.rewind()?;
            0
        }
        _ => return Err(Failure::new("The server didn’t send the file. Please try again later.")),
    };
    Ok((response.into_body().into_reader(), start))
}

fn agent() -> Agent {
    let config = Agent::config_builder()
        .http_status_as_error(false)
        .timeout_connect(Some(LONGEST_WAIT_FOR_SERVER))
        .timeout_recv_response(Some(LONGEST_WAIT_FOR_SERVER))
        .build();
    config.into()
}

fn copy(
    source: impl Read + Send + 'static,
    file: &mut File,
    mut received: u64,
    is_stopped: &AtomicBool,
    on_progress: impl Fn(u64),
) -> Result<u64, Failure> {
    let (sender, parts) = mpsc::sync_channel(PARTS_IN_MEMORY);
    // Nothing can interrupt a thread that waits for the server, so it isn't this one.
    thread::spawn(move || read(source, &sender));
    while !is_stopped.load(Ordering::SeqCst) {
        let part = match parts.recv_timeout(LONGEST_WAIT_FOR_SERVER) {
            Ok(Ok(part)) => part,
            Err(RecvTimeoutError::Disconnected) => break,
            Ok(Err(_)) | Err(RecvTimeoutError::Timeout) => {
                return Err(Failure::new("The connection broke off. Tom continues from here when you try again."));
            }
        };
        file.write_all(&part).map_err(readable)?;
        received += part.len() as u64;
        on_progress(received);
    }
    Ok(received)
}

/// Hands over everything until the end, or until nobody wants it any more.
fn read(mut source: impl Read, parts: &SyncSender<io::Result<Vec<u8>>>) {
    let mut buffer = vec![0; 1 << 16];
    loop {
        let part = match source.read(&mut buffer) {
            Ok(0) => return,
            Ok(length) => Ok(buffer[..length].to_vec()),
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(error) => Err(error),
        };
        if part.is_err() | parts.send(part).is_err() {
            return;
        }
    }
}

fn readable(error: io::Error) -> Failure {
    match error.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => {
            Failure::new("There isn’t enough space on this disk. Free some up, and try again.")
        }
        _ => error.into(),
    }
}

/// How much is still missing, for a check of the free space.
pub fn missing_size(part: &Path, size: u64) -> u64 {
    size.saturating_sub(fs::metadata(part).map_or(0, |part| part.len()))
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::time::Instant;

    use super::*;
    use crate::testing::TemporaryFolder;

    const SIZE: usize = 200_000;

    fn content() -> Vec<u8> {
        (0..SIZE).map(|index| (index / 7) as u8).collect()
    }

    struct Answer {
        status: u16,
        body: Vec<u8>,
        announced_length: Option<usize>,
    }

    /// Takes the place of the internet. Answers one request, and tells which part it asked for.
    fn serve(answer: impl FnOnce(Option<usize>) -> Answer + Send + 'static) -> (String, mpsc::Receiver<Option<usize>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/file", listener.local_addr().unwrap());
        let (tell, asked) = mpsc::channel();
        thread::spawn(move || {
            let (mut connection, _) = listener.accept().unwrap();
            let lines = BufReader::new(connection.try_clone().unwrap()).lines().map_while(Result::ok);
            let header: Vec<String> =
                lines.take_while(|line| !line.is_empty()).map(|line| line.to_lowercase()).collect();
            let start =
                header.iter().find_map(|line| line.strip_prefix("range: bytes=")?.strip_suffix('-')?.parse().ok());
            tell.send(start).unwrap();
            let Answer { status, body, announced_length } = answer(start);
            let length = announced_length.map_or_default(|length| format!("Content-Length: {length}\r\n"));
            write!(connection, "HTTP/1.1 {status} X\r\n{length}Connection: close\r\n\r\n").unwrap();
            drop(connection.write_all(&body));
        });
        (address, asked)
    }

    fn download_from(source: String, part: &Path) -> Result<(), Failure> {
        let (tell, ended) = mpsc::channel();
        let wanted = Wanted { source, size: SIZE as u64, part: part.to_owned() };
        let _download = FileDownload::start(wanted, |_| {}, move |result| tell.send(result).unwrap());
        ended.recv_timeout(Duration::from_secs(20)).unwrap()
    }

    fn rest(start: Option<usize>) -> Answer {
        let start = start.unwrap_or(0);
        let status = if start == 0 { 200 } else { 206 };
        Answer { status, body: content()[start..].to_vec(), announced_length: Some(SIZE - start) }
    }

    #[test]
    fn continues_where_it_stopped() {
        let folder = TemporaryFolder::new();
        let part = folder.join("file.part");
        fs::write(&part, &content()[..150_000]).unwrap();
        let (address, asked) = serve(rest);
        download_from(address.clone(), &part).unwrap();
        assert_eq!(asked.recv().unwrap(), Some(150_000));
        assert_eq!(fs::read(&part).unwrap(), content());
        // Nothing is left to ask for, and nobody would answer any more.
        download_from(address, &part).unwrap();
    }

    #[test]
    fn starts_again_if_the_server_does() {
        let folder = TemporaryFolder::new();
        let part = folder.join("file.part");
        fs::write(&part, [1; 1000]).unwrap();
        let (address, _asked) = serve(|_| rest(None));
        download_from(address, &part).unwrap();
        assert_eq!(fs::read(&part).unwrap(), content());
    }

    #[test]
    fn keeps_what_has_arrived_after_a_failure() {
        let folder = TemporaryFolder::new();
        let part = folder.join("file.part");
        fs::write(&part, &content()[..5000]).unwrap();
        // The connection breaks off.
        let (address, _asked) =
            serve(|_| Answer { status: 206, body: content()[5000..9000].to_vec(), announced_length: Some(195_000) });
        assert!(download_from(address, &part).is_err());
        assert_eq!(fs::read(&part).unwrap(), content()[..9000]);
        for (status, length) in
            [(200, Some(5)), (200, None), (206, Some(5)), (206, Some(SIZE)), (404, Some(5)), (416, Some(5))]
        {
            let (address, _asked) =
                serve(move |_| Answer { status, body: vec![1; length.unwrap_or(9)], announced_length: length });
            assert!(download_from(address, &part).is_err(), "{status}");
            assert_eq!(fs::read(&part).unwrap(), content()[..9000], "{status}");
        }
        let nobody = "http://127.0.0.1:1/file".to_owned();
        assert!(download_from(nobody, &part).is_err());
    }

    #[test]
    fn leaves_nothing_behind_when_it_is_discarded() {
        let folder = TemporaryFolder::new();
        let part = folder.join("file.part");
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/file", listener.local_addr().unwrap());
        let (tell, arrived) = mpsc::channel();
        let wanted = Wanted { source: address, size: SIZE as u64, part: part.clone() };
        let download = FileDownload::start(wanted, move |_| tell.send(()).unwrap(), |_| panic!("nobody waits for it"));
        // This server sends the beginning, and then nothing more.
        let (mut connection, _) = listener.accept().unwrap();
        write!(connection, "HTTP/1.1 200 OK\r\nContent-Length: {SIZE}\r\n\r\nbeginning").unwrap();
        arrived.recv_timeout(Duration::from_secs(20)).unwrap();
        let start = Instant::now();
        download.discard();
        assert!(!part.exists() && start.elapsed() < Duration::from_secs(1));
    }
}
