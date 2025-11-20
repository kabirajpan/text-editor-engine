use crate::tree::node::NodePtr;

mod cache;
pub mod search;
pub mod update;

pub use cache::{invalidate_finger, is_finger_valid};
pub use search::{finger_advance, tree_seek};
pub use update::insert_at_finger;

/// Cached cursor position for O(1) local operations
pub struct Finger {
    pub leaf: Option<NodePtr>, // Current leaf node
    pub offset_in_leaf: usize, // Offset within current leaf
    pub global_offset: u64,    // Global offset in buffer
    pub leaf_id: u64,          // Unique ID for current leaf
    pub version: u64,          // Buffer version for invalidation
}

impl Finger {
    /// Create finger at start of file
    pub fn new(root: NodePtr) -> Self {
        Self {
            leaf: Some(root), // Fix: wrap in Some
            offset_in_leaf: 0,
            global_offset: 0,
            leaf_id: root as u64,
            version: 0,
        }
    }

    /// Move finger locally (O(1) if within same leaf)
    pub fn advance(
        &mut self,
        delta: isize,
        tree: &crate::tree::node::Node,
    ) -> Result<(), &'static str> {
        crate::finger::search::finger_advance(self, delta, tree)
    }

    /// Jump to arbitrary position (O(log n))
    pub fn seek(
        &mut self,
        position: usize,
        tree: &crate::tree::node::Node,
    ) -> Result<(), &'static str> {
        crate::finger::search::tree_seek(self, position, tree)
    }

    /// Check if finger is still valid
    pub fn is_valid(&self, tree: &crate::tree::node::Node) -> bool {
        crate::finger::cache::is_finger_valid(self, tree)
    }
}
