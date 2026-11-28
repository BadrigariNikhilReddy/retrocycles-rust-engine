//! A streamed record of the commands passed to a fixed-rate simulation.
//!
//! Version 1 stores a header followed by one byte of input per tick. Replay
//! callers must start with the same world and simulation settings used for
//! recording. This format contains inputs, so it does not preserve that state.

use crate::clock::TICKS_PER_SECOND;
use std::io::{self, Read, Write};

// Eight-byte magic, version, then the tick rate as a little-endian u16.
const HEADER: [u8; 11] = {
    let mut header = *b"RUSTTICK\x01\x00\x00";
    let [low, high] = (TICKS_PER_SECOND as u16).to_le_bytes();
    header[9] = low;
    header[10] = high;
    header
};
const LEFT: u8 = 1 << 0;
const RIGHT: u8 = 1 << 1;
const BRAKE: u8 = 1 << 2;
const RESTART: u8 = 1 << 3;
const INPUT_MASK: u8 = LEFT | RIGHT | BRAKE | RESTART;

#[derive(Default, Clone, Copy, Debug, Eq, PartialEq)]
pub struct InputFrame {
    pub left: bool,
    pub right: bool,
    pub brake: bool,
    pub restart: bool,
}

impl InputFrame {
    pub(crate) fn to_bits(self) -> u8 {
        (u8::from(self.left) * LEFT)
            | (u8::from(self.right) * RIGHT)
            | (u8::from(self.brake) * BRAKE)
            | (u8::from(self.restart) * RESTART)
    }

    pub(crate) fn from_bits(bits: u8) -> Option<Self> {
        (bits & !INPUT_MASK == 0).then_some(Self {
            left: bits & LEFT != 0,
            right: bits & RIGHT != 0,
            brake: bits & BRAKE != 0,
            restart: bits & RESTART != 0,
        })
    }
}

pub struct ReplayWriter<W: Write> {
    writer: W,
}

impl<W: Write> ReplayWriter<W> {
    pub fn new(mut writer: W) -> io::Result<Self> {
        writer.write_all(&HEADER)?;
        Ok(Self { writer })
    }

    pub fn write_frame(&mut self, frame: InputFrame) -> io::Result<()> {
        self.writer.write_all(&[frame.to_bits()])
    }

    pub fn finish(mut self) -> io::Result<()> {
        self.writer.flush()
    }
}

pub struct ReplayReader<R: Read> {
    reader: R,
}

impl<R: Read> ReplayReader<R> {
    pub fn new(mut reader: R) -> io::Result<Self> {
        let mut header = [0; HEADER.len()];
        reader.read_exact(&mut header)?;
        if header != HEADER {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid or unsupported replay header",
            ));
        }
        Ok(Self { reader })
    }

    pub fn read_frame(&mut self) -> io::Result<Option<InputFrame>> {
        let mut buffer = [0];
        match self.reader.read_exact(&mut buffer) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
            Err(error) => return Err(error),
        }
        let [bits] = buffer;
        InputFrame::from_bits(bits).map(Some).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "replay frame uses reserved input bits",
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replays_multiple_ticks_in_order() -> io::Result<()> {
        let frames = [
            InputFrame {
                left: true,
                brake: true,
                ..InputFrame::default()
            },
            InputFrame::default(),
            InputFrame {
                right: true,
                restart: true,
                ..InputFrame::default()
            },
        ];
        let mut bytes = Vec::new();
        let mut writer = ReplayWriter::new(&mut bytes)?;
        for frame in frames {
            writer.write_frame(frame)?;
        }
        writer.finish()?;
        let mut reader = ReplayReader::new(bytes.as_slice())?;
        for frame in frames {
            assert_eq!(reader.read_frame()?, Some(frame));
        }
        assert_eq!(reader.read_frame()?, None);
        Ok(())
    }

    #[test]
    fn rejects_incompatible_headers_and_unknown_inputs() -> io::Result<()> {
        let mut bytes = HEADER.to_vec();
        bytes[8] = 2;
        assert!(
            matches!(ReplayReader::new(bytes.as_slice()), Err(error) if error.kind() == io::ErrorKind::InvalidData)
        );
        assert!(
            matches!(ReplayReader::new(&bytes[..8]), Err(error) if error.kind() == io::ErrorKind::UnexpectedEof)
        );
        bytes[8] = 1;
        bytes.push(0x80);
        let mut reader = ReplayReader::new(bytes.as_slice())?;
        assert_eq!(
            reader.read_frame().unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        Ok(())
    }
}
