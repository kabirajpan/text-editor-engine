use crate::core::buffer;

#[derive(Debug, Clone, PartialEq)]
pub enum TreeError {
    InvalidChildCount {
        node: u64,
        count: usize,
    },
    ByteCountMismatch {
        node: u64,
        child: u64,
        expected: u64,
        actual: u64,
    },
    NullChild {
        node: u64,
        index: usize,
    },
    InvalidBufferId {
        piece_index: usize,
        buffer_id: u32,
    },
    PieceOutOfBounds {
        piece_index: usize,
        buffer_id: u32,
        start: u32,
        length: u32,
        buffer_len: usize,
    },
    LeafByteCountMismatch {
        leaf: u64,
        expected: u64,
        actual: u64,
    },
    InvalidUtf8,
    RecoveryFailed,
    BufferError(String), // Add this variant
}

impl std::fmt::Display for TreeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TreeError::InvalidChildCount { node, count } => {
                write!(f, "Node {} has invalid child count: {}", node, count)
            }
            TreeError::ByteCountMismatch {
                node,
                child,
                expected,
                actual,
            } => write!(
                f,
                "Node {} child {} byte count mismatch: expected {}, got {}",
                node, child, expected, actual
            ),
            TreeError::NullChild { node, index } => {
                write!(f, "Node {} has null child at index {}", node, index)
            }
            TreeError::InvalidBufferId {
                piece_index,
                buffer_id,
            } => write!(
                f,
                "Piece {} has invalid buffer ID: {}",
                piece_index, buffer_id
            ),
            TreeError::PieceOutOfBounds {
                piece_index,
                buffer_id,
                start,
                length,
                buffer_len,
            } => write!(
                f,
                "Piece {} (buffer {}, start {}, length {}) exceeds buffer length {}",
                piece_index, buffer_id, start, length, buffer_len
            ),
            TreeError::LeafByteCountMismatch {
                leaf,
                expected,
                actual,
            } => write!(
                f,
                "Leaf {} byte count mismatch: expected {}, got {}",
                leaf, expected, actual
            ),
            TreeError::InvalidUtf8 => write!(f, "Invalid UTF-8 in buffer"),
            TreeError::RecoveryFailed => write!(f, "Tree recovery failed"),
            TreeError::BufferError(msg) =>
            // Add this match arm
            {
                write!(f, "Buffer error: {}", msg)
            }
        }
    }
}

impl std::error::Error for TreeError {}

// Add this conversion implementation
impl From<buffer::Error> for TreeError {
    fn from(err: buffer::Error) -> Self {
        TreeError::BufferError(err.to_string())
    }
}
