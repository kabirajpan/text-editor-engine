#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece {
    pub buffer_id: u32,
    pub start: u32,
    pub length: u32,
}

impl Piece {
    pub fn from_original(start: usize, length: usize) -> Self {
        Self {
            buffer_id: 0,
            start: start as u32,
            length: length as u32,
        }
    }

    pub fn from_add_buffer(start: usize, length: usize) -> Self {
        Self {
            buffer_id: 1,
            start: start as u32,
            length: length as u32,
        }
    }

    pub fn end(&self) -> usize {
        (self.start + self.length) as usize
    }

    pub fn is_empty(&self) -> bool {
        self.length == 0
    }

    pub fn split_at(&self, pos: usize) -> (Piece, Piece) {
        let left = Piece {
            buffer_id: self.buffer_id,
            start: self.start,
            length: pos as u32,
        };

        let right = Piece {
            buffer_id: self.buffer_id,
            start: self.start + pos as u32,
            length: self.length - pos as u32,
        };

        (left, right)
    }
}
