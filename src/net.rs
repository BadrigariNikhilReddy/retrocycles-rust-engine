//! Reliable, ordered exchange of fixed tick inputs between two Rust peers.
//!
//! Each peer runs its own simulation. The handshake checks a caller-provided
//! simulation signature before either side can produce ticks.

use crate::clock::TICKS_PER_SECOND;
use crate::replay::InputFrame;
use std::collections::VecDeque;
use std::io::{self, ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::time::{Duration, Instant};

const MAGIC: &[u8; 8] = b"RUSTPEER";
const PROTOCOL_VERSION: u8 = 1;
const HEADER_LEN: usize = 20;
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_PENDING: usize = 16;

pub struct Peer {
    stream: TcpStream,
    seat: usize,
    local: VecDeque<InputFrame>,
    remote: VecDeque<InputFrame>,
    // Number of local frames at the front of the queue already sent.
    sent: usize,
    read_error: Option<io::Error>,
    write_error: Option<io::Error>,
}

impl Peer {
    /// Listen for one peer. Waiting for a connection is blocking.
    pub fn host(addr: SocketAddr, signature: u64) -> io::Result<Self> {
        Self::accept(TcpListener::bind(addr)?, signature)
    }

    /// Accept one peer from a listener that has already been bound.
    pub fn accept(listener: TcpListener, signature: u64) -> io::Result<Self> {
        let (stream, _) = listener.accept()?;
        Self::handshake(stream, 0, signature)
    }

    pub fn join(addr: SocketAddr, signature: u64) -> io::Result<Self> {
        let stream = TcpStream::connect_timeout(&addr, HANDSHAKE_TIMEOUT)?;
        Self::handshake(stream, 1, signature)
    }

    fn handshake(mut stream: TcpStream, seat: usize, signature: u64) -> io::Result<Self> {
        stream.set_nodelay(true)?;
        let deadline = Instant::now() + HANDSHAKE_TIMEOUT;
        let outgoing = header(seat, signature);
        let mut remaining = outgoing.as_slice();
        while !remaining.is_empty() {
            stream.set_write_timeout(Some(time_left(deadline)?))?;
            match stream.write(remaining) {
                Ok(0) => {
                    return Err(io::Error::new(
                        ErrorKind::WriteZero,
                        "peer handshake stalled",
                    ));
                }
                Ok(written) => remaining = &remaining[written..],
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) => return Err(handshake_error(error)),
            }
        }
        let mut incoming = [0; HEADER_LEN];
        let mut offset = 0;
        while offset < incoming.len() {
            stream.set_read_timeout(Some(time_left(deadline)?))?;
            match stream.read(&mut incoming[offset..]) {
                Ok(0) => {
                    return Err(io::Error::new(
                        ErrorKind::UnexpectedEof,
                        "peer disconnected during handshake",
                    ));
                }
                Ok(read) => offset += read,
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) => return Err(handshake_error(error)),
            }
        }
        let expected = header(1 - seat, signature);
        if incoming[..12] != expected[..12] {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                "incompatible peer protocol or seat",
            ));
        }
        if incoming[12..] != expected[12..] {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                "peer is using a different simulation configuration",
            ));
        }
        stream.set_read_timeout(None)?;
        stream.set_write_timeout(None)?;
        stream.set_nonblocking(true)?;
        Ok(Self {
            stream,
            seat,
            local: VecDeque::new(),
            remote: VecDeque::new(),
            sent: 0,
            read_error: None,
            write_error: None,
        })
    }

    pub fn seat(&self) -> usize {
        self.seat
    }

    /// Whether another local frame can be queued for a future tick.
    pub fn can_queue(&self) -> bool {
        self.read_error.is_none() && self.write_error.is_none() && self.local.len() < MAX_PENDING
    }

    pub fn queue_input(&mut self, frame: InputFrame) -> io::Result<()> {
        if let Some(error) = self.read_error.as_ref().or(self.write_error.as_ref()) {
            return Err(copy_error(error));
        }
        if !self.can_queue() {
            return Err(io::Error::new(
                ErrorKind::WouldBlock,
                "local input queue is full",
            ));
        }
        self.local.push_back(frame);
        Ok(())
    }

    /// Service both directions without blocking, then return at most one
    /// complete tick. Frame order is always host, guest.
    pub fn poll_tick(&mut self) -> io::Result<Option<[InputFrame; 2]>> {
        if self.write_error.is_none() {
            self.write_error = self.flush_inputs().err();
        }
        if self.read_error.is_none() {
            self.read_error = self.read_inputs().err();
        }
        if self.sent > 0 {
            if let Some(remote) = self.remote.pop_front() {
                let local = self.local.pop_front().expect("sent frame is queued");
                self.sent -= 1;
                let frames = if self.seat == 0 {
                    [local, remote]
                } else {
                    [remote, local]
                };
                return Ok(Some(frames));
            }
        }
        if let Some(error) = self.read_error.as_ref().or(self.write_error.as_ref()) {
            return Err(copy_error(error));
        }
        Ok(None)
    }

    fn flush_inputs(&mut self) -> io::Result<()> {
        let mut bytes = [0; MAX_PENDING];
        let count = self.local.len() - self.sent;
        if count == 0 {
            return Ok(());
        }
        for (byte, frame) in bytes.iter_mut().zip(self.local.iter().skip(self.sent)) {
            *byte = frame.to_bits();
        }
        match self.stream.write(&bytes[..count]) {
            Ok(0) => Err(io::Error::new(
                ErrorKind::WriteZero,
                "peer stopped receiving inputs",
            )),
            Ok(written) => {
                self.sent += written;
                Ok(())
            }
            Err(error)
                if matches!(error.kind(), ErrorKind::Interrupted | ErrorKind::WouldBlock) =>
            {
                Ok(())
            }
            Err(error) => Err(error),
        }
    }

    fn read_inputs(&mut self) -> io::Result<()> {
        let mut bytes = [0; MAX_PENDING];
        let available = MAX_PENDING - self.remote.len();
        if available == 0 {
            return Ok(());
        }
        match self.stream.read(&mut bytes[..available]) {
            Ok(0) => Err(io::Error::new(
                ErrorKind::UnexpectedEof,
                "peer disconnected",
            )),
            Ok(received) => {
                for &byte in &bytes[..received] {
                    self.remote.push_back(decode(byte)?);
                }
                Ok(())
            }
            Err(error)
                if matches!(error.kind(), ErrorKind::Interrupted | ErrorKind::WouldBlock) =>
            {
                Ok(())
            }
            Err(error) => Err(error),
        }
    }
}

fn header(seat: usize, signature: u64) -> [u8; HEADER_LEN] {
    let mut bytes = [0; HEADER_LEN];
    bytes[..8].copy_from_slice(MAGIC);
    bytes[8] = PROTOCOL_VERSION;
    bytes[9..11].copy_from_slice(&(TICKS_PER_SECOND as u16).to_le_bytes());
    bytes[11] = seat as u8;
    bytes[12..].copy_from_slice(&signature.to_le_bytes());
    bytes
}

fn time_left(deadline: Instant) -> io::Result<Duration> {
    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        Err(io::Error::new(
            ErrorKind::TimedOut,
            "peer handshake timed out",
        ))
    } else {
        Ok(remaining)
    }
}

fn handshake_error(error: io::Error) -> io::Error {
    if matches!(error.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock) {
        io::Error::new(ErrorKind::TimedOut, "peer handshake timed out")
    } else {
        error
    }
}

fn copy_error(error: &io::Error) -> io::Error {
    io::Error::new(error.kind(), error.to_string())
}

fn decode(bits: u8) -> io::Result<InputFrame> {
    InputFrame::from_bits(bits)
        .ok_or_else(|| io::Error::new(ErrorKind::InvalidData, "peer input uses reserved bits"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Shutdown;
    use std::thread;

    fn peers() -> io::Result<(Peer, Peer)> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let addr = listener.local_addr()?;
        let host = thread::spawn(move || Peer::accept(listener, 123));
        let guest = Peer::join(addr, 123)?;
        Ok((host.join().unwrap()?, guest))
    }

    #[test]
    fn bounds_queues_and_delivers_ticks_in_seat_order() -> io::Result<()> {
        let (mut host, mut guest) = peers()?;
        assert_eq!((host.seat(), guest.seat()), (0, 1));
        let expected: Vec<_> = (0..MAX_PENDING)
            .map(|i| {
                [
                    decode((i % 16) as u8).unwrap(),
                    decode((15 - i % 16) as u8).unwrap(),
                ]
            })
            .collect();
        for [left, right] in expected.iter().copied() {
            host.queue_input(left)?;
            guest.queue_input(right)?;
        }
        assert!(!host.can_queue());
        assert_eq!(
            host.queue_input(InputFrame::default()).unwrap_err().kind(),
            ErrorKind::WouldBlock
        );
        let mut host_ticks = Vec::new();
        let mut guest_ticks = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(3);
        while host_ticks.len() < expected.len() || guest_ticks.len() < expected.len() {
            assert!(Instant::now() < deadline, "input delivery timed out");
            host_ticks.extend(host.poll_tick()?);
            guest_ticks.extend(guest.poll_tick()?);
            if host_ticks.len() < expected.len() || guest_ticks.len() < expected.len() {
                thread::sleep(Duration::from_millis(1));
            }
        }
        assert!(host.can_queue());
        assert_eq!(host_ticks, expected);
        assert_eq!(guest_ticks, expected);
        Ok(())
    }

    #[test]
    fn rejects_mismatched_signatures() -> io::Result<()> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let addr = listener.local_addr()?;
        let host = thread::spawn(move || Peer::accept(listener, 123));
        let guest = Peer::join(addr, 321);
        assert_eq!(guest.err().unwrap().kind(), ErrorKind::InvalidData);
        assert_eq!(
            host.join().unwrap().err().unwrap().kind(),
            ErrorKind::InvalidData
        );
        Ok(())
    }

    #[test]
    fn delivers_valid_frames_before_reporting_disconnect() -> io::Result<()> {
        let (mut host, mut guest) = peers()?;
        let local = InputFrame {
            left: true,
            ..InputFrame::default()
        };
        let remote = InputFrame {
            right: true,
            ..InputFrame::default()
        };
        host.queue_input(local)?;
        host.queue_input(local)?;
        guest.stream.set_nonblocking(false)?;
        guest
            .stream
            .set_write_timeout(Some(Duration::from_secs(3)))?;
        guest
            .stream
            .write_all(&[remote.to_bits(), remote.to_bits()])?;
        guest.stream.shutdown(Shutdown::Write)?;
        let mut ticks = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            assert!(Instant::now() < deadline, "disconnect was not delivered");
            match host.poll_tick() {
                Ok(Some(tick)) => ticks.push(tick),
                Ok(None) => thread::sleep(Duration::from_millis(1)),
                Err(error) => {
                    assert_eq!(error.kind(), ErrorKind::UnexpectedEof);
                    break;
                }
            }
        }
        assert_eq!(ticks, [[local, remote]; 2]);
        Ok(())
    }
}
