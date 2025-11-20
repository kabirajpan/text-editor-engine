use crate::core::constants::ADD_BUFFER_CAPACITY;
use crate::core::piece::Piece;
use std::path::Path;

pub struct Buffer {
    original_buffer: Vec<u8>,
    add_buffer: Vec<u8>,
    total_bytes: u64,
    total_lines: u64,
    pieces: Vec<Piece>,
}

#[derive(Debug)]
pub enum Error {
    OutOfBounds { pos: usize, max: u64 },
    InvalidUtf8,
    IOError(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::OutOfBounds { pos, max } => {
                write!(f, "Position {} out of bounds (max: {})", pos, max)
            }
            Error::InvalidUtf8 => write!(f, "Invalid UTF-8 text"),
            Error::IOError(msg) => write!(f, "IO error: {}", msg),
        }
    }
}

impl std::error::Error for Error {}

type Result<T> = std::result::Result<T, Error>;

impl Buffer {
    pub fn new() -> Self {
        Self {
            original_buffer: Vec::new(),
            add_buffer: Vec::with_capacity(ADD_BUFFER_CAPACITY),
            total_bytes: 0,
            total_lines: 0,
            pieces: Vec::new(),
        }
    }

    pub fn from_file(path: &Path) -> Result<Self> {
        let content = std::fs::read(path).map_err(|e| Error::IOError(e.to_string()))?;

        let total_lines = content.iter().filter(|&&b| b == b'\n').count() as u64;

        let pieces = if !content.is_empty() {
            vec![Piece::from_original(0, content.len())]
        } else {
            Vec::new()
        };

        Ok(Self {
            original_buffer: content,
            add_buffer: Vec::with_capacity(ADD_BUFFER_CAPACITY),
            total_bytes: pieces.iter().map(|p| p.length as u64).sum(),
            total_lines,
            pieces,
        })
    }

    pub fn from_string(text: &str) -> Result<Self> {
        let content = text.as_bytes().to_vec();
        let total_lines = content.iter().filter(|&&b| b == b'\n').count() as u64;

        let pieces = if !content.is_empty() {
            vec![Piece::from_original(0, content.len())]
        } else {
            Vec::new()
        };

        Ok(Self {
            original_buffer: content,
            add_buffer: Vec::with_capacity(ADD_BUFFER_CAPACITY),
            total_bytes: pieces.iter().map(|p| p.length as u64).sum(),
            total_lines,
            pieces,
        })
    }

    pub fn insert(&mut self, pos: usize, text: &str) -> Result<()> {
        if pos > self.total_bytes as usize {
            return Err(Error::OutOfBounds {
                pos,
                max: self.total_bytes,
            });
        }

        if text.is_empty() {
            return Ok(());
        }

        let text_bytes = text.as_bytes();
        let new_lines = text_bytes.iter().filter(|&&b| b == b'\n').count() as u64;

        let add_start = self.add_buffer.len();
        self.add_buffer.extend_from_slice(text_bytes);
        let new_piece = Piece::from_add_buffer(add_start, text_bytes.len());

        self.insert_piece(pos, new_piece);

        self.total_bytes += text_bytes.len() as u64;
        self.total_lines += new_lines;

        Ok(())
    }

    pub fn delete(&mut self, range: std::ops::Range<usize>) -> Result<()> {
        if range.start > range.end || range.end > self.total_bytes as usize {
            return Err(Error::OutOfBounds {
                pos: range.end,
                max: self.total_bytes,
            });
        }

        if range.start == range.end {
            return Ok(());
        }

        let deleted_text = self.get_text(range.clone())?;
        let deleted_lines = deleted_text
            .as_bytes()
            .iter()
            .filter(|&&b| b == b'\n')
            .count() as u64;

        self.delete_range(range.start, range.end - range.start);

        self.total_bytes -= (range.end - range.start) as u64;
        self.total_lines -= deleted_lines;

        Ok(())
    }

    pub fn replace(&mut self, range: std::ops::Range<usize>, text: &str) -> Result<()> {
        self.delete(range.clone())?;
        self.insert(range.start, text)
    }

    pub fn get_text(&self, range: std::ops::Range<usize>) -> Result<String> {
        if range.start > range.end || range.end > self.total_bytes as usize {
            return Err(Error::OutOfBounds {
                pos: range.end,
                max: self.total_bytes,
            });
        }

        let mut result = Vec::new();
        let mut pos = 0;

        for piece in &self.pieces {
            let piece_start = pos;
            let piece_end = pos + piece.length as usize;

            if piece_end > range.start && piece_start < range.end {
                let overlap_start = range.start.max(piece_start) - piece_start;
                let overlap_end = range.end.min(piece_end) - piece_start;

                let slice = match piece.buffer_id {
                    0 => {
                        &self.original_buffer[piece.start as usize + overlap_start
                            ..piece.start as usize + overlap_end]
                    }
                    1 => {
                        &self.add_buffer[piece.start as usize + overlap_start
                            ..piece.start as usize + overlap_end]
                    }
                    _ => panic!("Invalid buffer ID"),
                };

                result.extend_from_slice(slice);
            }

            pos = piece_end;
            if pos >= range.end {
                break;
            }
        }

        String::from_utf8(result).map_err(|_| Error::InvalidUtf8)
    }

    pub fn to_string(&self) -> Result<String> {
        self.get_text(0..self.total_bytes as usize)
    }

    pub fn total_bytes(&self) -> u64 {
        self.total_bytes
    }

    pub fn total_lines(&self) -> u64 {
        self.total_lines
    }

    pub fn memory_usage(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.original_buffer.capacity()
            + self.add_buffer.capacity()
            + self.pieces.capacity() * std::mem::size_of::<Piece>()
    }

    fn insert_piece(&mut self, pos: usize, new_piece: Piece) {
        if self.pieces.is_empty() {
            self.pieces.push(new_piece);
            return;
        }

        let mut current_pos = 0;
        for i in 0..self.pieces.len() {
            let piece = &self.pieces[i];
            let piece_end = current_pos + piece.length as usize;

            if pos == current_pos {
                self.pieces.insert(i, new_piece);
                return;
            } else if pos == piece_end {
                self.pieces.insert(i + 1, new_piece);
                return;
            } else if pos > current_pos && pos < piece_end {
                let split_pos = pos - current_pos;
                let (left, right) = piece.split_at(split_pos);

                self.pieces[i] = left;
                self.pieces.insert(i + 1, new_piece);
                if !right.is_empty() {
                    self.pieces.insert(i + 2, right);
                }
                return;
            }

            current_pos = piece_end;
        }

        self.pieces.push(new_piece);
    }

    fn delete_range(&mut self, start: usize, length: usize) {
        if length == 0 {
            return;
        }

        let end = start + length;
        let mut current_pos = 0;
        let mut new_pieces = Vec::new();

        for piece in &self.pieces {
            let piece_start = current_pos;
            let piece_end = current_pos + piece.length as usize;

            if piece_end <= start || piece_start >= end {
                new_pieces.push(*piece);
            } else if piece_start >= start && piece_end <= end {
                // Skip this piece (it's fully deleted)
            } else if piece_start < start && piece_end > end {
                let split1 = start - piece_start;
                let split2 = end - piece_start;
                let (left, middle_right) = piece.split_at(split1);
                let (_middle, right) = middle_right.split_at(split2 - split1);

                if !left.is_empty() {
                    new_pieces.push(left);
                }
                if !right.is_empty() {
                    new_pieces.push(right);
                }
            } else if piece_start < start {
                let split_pos = start - piece_start;
                let (left, _right) = piece.split_at(split_pos);
                if !left.is_empty() {
                    new_pieces.push(left);
                }
            } else if piece_end > end {
                let split_pos = end - piece_start;
                let (_left, right) = piece.split_at(split_pos);
                if !right.is_empty() {
                    new_pieces.push(right);
                }
            }

            current_pos = piece_end;
        }

        self.pieces = new_pieces;
    }
}

impl Default for Buffer {
    fn default() -> Self {
        Self::new()
    }
}
