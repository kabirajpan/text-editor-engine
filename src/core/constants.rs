// Tree structure constants
pub const FANOUT: usize = 16;
pub const MIN_CHILDREN: usize = FANOUT / 2;
pub const MAX_CHILDREN: usize = FANOUT;

// Leaf node sizing
pub const TARGET_LEAF_SIZE: usize = 8 * 1024;
pub const MAX_LEAF_SIZE: usize = 12 * 1024;
pub const MIN_LEAF_SIZE: usize = 4 * 1024;

// Piece management
pub const MAX_PIECE_SIZE: u32 = 16 * 1024;

// Buffer and performance
pub const ADD_BUFFER_CAPACITY: usize = 1024 * 1024; // Add this line
pub const LINE_SAMPLE_INTERVAL: usize = 128;
