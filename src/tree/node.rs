use crate::core::constants::FANOUT;
use crate::core::piece::Piece;

pub type NodePtr = *mut Node;

pub enum Node {
    Internal(InternalNode),
    Leaf(LeafNode),
}

pub struct InternalNode {
    pub children: [Option<NodePtr>; FANOUT],
    pub num_children: usize,
    pub byte_counts: [u64; FANOUT],
    pub line_counts: [u64; FANOUT],
}

pub struct LeafNode {
    pub pieces: Vec<Piece>,
    pub next: Option<NodePtr>, // CHANGED: Use NodePtr instead of *mut LeafNode
    pub prev: Option<NodePtr>, // CHANGED: Use NodePtr instead of *mut LeafNode
}

impl InternalNode {
    pub fn new() -> Self {
        Self {
            children: [None; FANOUT],
            num_children: 0,
            byte_counts: [0; FANOUT],
            line_counts: [0; FANOUT],
        }
    }

    pub fn find_child(&self, byte_offset: u64) -> (usize, u64) {
        let mut accumulated = 0;
        for i in 0..self.num_children {
            if accumulated + self.byte_counts[i] > byte_offset {
                return (i, accumulated);
            }
            accumulated += self.byte_counts[i];
        }
        (
            self.num_children - 1,
            accumulated - self.byte_counts[self.num_children - 1],
        )
    }

    pub fn should_rebalance(&self) -> bool {
        self.num_children < crate::core::constants::MIN_CHILDREN
    }

    pub fn should_split(&self) -> bool {
        self.num_children > crate::core::constants::MAX_CHILDREN
    }

    pub fn total_bytes(&self) -> u64 {
        self.byte_counts[0..self.num_children].iter().sum()
    }

    pub fn find_child_index(&self, child_ptr: NodePtr) -> usize {
        for i in 0..self.num_children {
            if self.children[i] == Some(child_ptr) {
                return i;
            }
        }
        usize::MAX
    }
}

impl LeafNode {
    pub fn new() -> Self {
        Self {
            pieces: Vec::new(),
            next: None,
            prev: None,
        }
    }

    pub fn total_bytes(&self) -> u64 {
        self.pieces.iter().map(|p| p.length as u64).sum()
    }

    pub fn should_split(&self) -> bool {
        self.total_bytes() > crate::core::constants::MAX_LEAF_SIZE as u64
    }
    pub fn should_merge(&self) -> bool {
        self.total_bytes() < crate::core::constants::MIN_LEAF_SIZE as u64
    }
}
