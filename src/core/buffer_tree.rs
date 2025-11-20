use crate::core::constants::ADD_BUFFER_CAPACITY;
use crate::core::piece::Piece;
use crate::core::tree_error::TreeError;
use crate::finger::Finger;
use crate::tree::node::{LeafNode, Node, NodePtr};

pub struct BufferTree {
    pub root: NodePtr,            // Add pub
    pub original_buffer: Vec<u8>, // Add pub
    pub add_buffer: Vec<u8>,      // Add pub
    pub total_bytes: u64,         // Add pub
    pub total_lines: u64,         // Add pub
    pub finger: Finger,           // Add pub
}

impl BufferTree {
    pub fn new() -> Self {
        // Create initial leaf node
        let leaf = LeafNode::new();
        let root = Box::into_raw(Box::new(Node::Leaf(leaf)));

        Self {
            root,
            original_buffer: Vec::new(),
            add_buffer: Vec::with_capacity(ADD_BUFFER_CAPACITY),
            total_bytes: 0,
            total_lines: 1,            // Fix: Empty buffer has 1 line
            finger: Finger::new(root), // Initialize finger
        }
    }

    /// Validate tree invariants and consistency
    pub fn count_total_pieces(&self) -> u64 {
        let mut count = 0;
        self.traverse_leaves(|leaf| {
            count += leaf.pieces.len() as u64;
        });
        count
    }
    pub fn validate_tree(&self) -> Result<(), TreeError> {
        unsafe { self.validate_node(self.root, 0) }
    }

    unsafe fn validate_node(&self, node_ptr: NodePtr, depth: usize) -> Result<(), TreeError> {
        match &*node_ptr {
            Node::Internal(internal) => {
                // Check children count bounds
                if internal.num_children < crate::core::constants::MIN_CHILDREN
                    || internal.num_children > crate::core::constants::MAX_CHILDREN
                {
                    return Err(TreeError::InvalidChildCount {
                        node: node_ptr as u64,
                        count: internal.num_children,
                    });
                }

                // Check byte counts consistency
                let mut _total_bytes = 0; // Prefix with underscore since it's only used for validation
                for i in 0..internal.num_children {
                    if let Some(child) = internal.children[i] {
                        let child_bytes = match &*child {
                            Node::Leaf(leaf) => leaf.total_bytes(),
                            Node::Internal(child_internal) => child_internal.total_bytes(),
                        };

                        if internal.byte_counts[i] != child_bytes {
                            return Err(TreeError::ByteCountMismatch {
                                node: node_ptr as u64,
                                child: child as u64,
                                expected: child_bytes,
                                actual: internal.byte_counts[i],
                            });
                        }

                        _total_bytes += child_bytes; // Now it's used

                        // Recurse into child
                        self.validate_node(child, depth + 1)?;
                    } else {
                        return Err(TreeError::NullChild {
                            node: node_ptr as u64,
                            index: i,
                        });
                    }
                }

                Ok(())
            }
            Node::Leaf(leaf) => {
                // Check piece validity
                let mut total_bytes = 0;
                for (i, piece) in leaf.pieces.iter().enumerate() {
                    // Validate piece bounds
                    let buffer = match piece.buffer_id {
                        0 => &self.original_buffer,
                        1 => &self.add_buffer,
                        _ => {
                            return Err(TreeError::InvalidBufferId {
                                piece_index: i,
                                buffer_id: piece.buffer_id,
                            })
                        }
                    };

                    if piece.start as usize + piece.length as usize > buffer.len() {
                        return Err(TreeError::PieceOutOfBounds {
                            piece_index: i,
                            buffer_id: piece.buffer_id,
                            start: piece.start,
                            length: piece.length,
                            buffer_len: buffer.len(),
                        });
                    }

                    total_bytes += piece.length as u64;
                }

                // Verify leaf total_bytes matches sum of pieces
                if leaf.total_bytes() != total_bytes {
                    return Err(TreeError::LeafByteCountMismatch {
                        leaf: node_ptr as u64,
                        expected: total_bytes,
                        actual: leaf.total_bytes(),
                    });
                }

                Ok(())
            }
        }
    }

    /// Recover from invalid state by rebuilding tree
    pub fn recover_tree(&mut self) -> Result<(), TreeError> {
        // Save current content
        let content = self.to_string().map_err(|_| TreeError::InvalidUtf8)?;

        // Rebuild tree from scratch
        *self = BufferTree::new();
        self.insert(0, &content)?;

        Ok(())
    }

    pub fn insert(&mut self, pos: usize, text: &str) -> Result<(), crate::core::buffer::Error> {
        // Use finger if position matches current location
        if pos == self.finger.global_offset as usize {
            // FAST PATH: O(1) insert at cursor
            crate::finger::insert_at_finger(
                &mut self.finger,
                text,
                &mut self.add_buffer,
                &mut self.total_bytes,
                &mut self.total_lines,
                self.root,
            )
        } else {
            // SLOW PATH: O(log n) insert at arbitrary position
            if text.is_empty() {
                return Ok(());
            }

            let text_bytes = text.as_bytes();
            let new_lines = text_bytes.iter().filter(|&&b| b == b'\n').count() as u64;

            let add_start = self.add_buffer.len();
            self.add_buffer.extend_from_slice(text_bytes);
            let new_piece = Piece::from_add_buffer(add_start, text_bytes.len());

            // Move finger to position and insert
            self.finger.seek(pos, unsafe { &*self.root }).map_err(|_| {
                crate::core::buffer::Error::IOError("Failed to seek to position".to_string())
            })?;

            self.insert_into_tree(pos, new_piece);

            self.total_bytes += text_bytes.len() as u64;
            self.total_lines += new_lines;
            self.auto_coalesce_if_needed();

            Ok(())
        }
    }
    pub fn delete(
        &mut self,
        range: std::ops::Range<usize>,
    ) -> Result<(), crate::core::buffer::Error> {
        if range.start > range.end || range.end > self.total_bytes as usize {
            return Err(crate::core::buffer::Error::OutOfBounds {
                pos: range.end,
                max: self.total_bytes,
            });
        }

        if range.start == range.end {
            return Ok(());
        }

        // Get the text to be deleted to count lines
        let deleted_text = self.get_text(range.clone())?;
        let deleted_lines = deleted_text
            .as_bytes()
            .iter()
            .filter(|&&b| b == b'\n')
            .count() as u64;

        // Perform the deletion in the tree
        self.delete_from_tree(range.start, range.end - range.start);

        self.total_bytes -= (range.end - range.start) as u64;
        self.total_lines -= deleted_lines;
        self.auto_coalesce_if_needed();

        Ok(())
    }

    fn delete_from_tree(&mut self, start: usize, length: usize) {
        if length == 0 {
            return;
        }

        let end = start + length;

        // Collect all leaf nodes that need modification
        let mut leaves_to_process = Vec::new();
        self.collect_leaves_in_range(start, end, &mut leaves_to_process, 0);

        for (leaf_ptr, leaf_start, _leaf_end) in leaves_to_process {
            unsafe {
                if let Node::Leaf(leaf) = &mut *leaf_ptr {
                    let mut new_pieces = Vec::new();
                    let mut current_leaf_pos = 0;

                    for piece in &leaf.pieces {
                        let piece_start_global = leaf_start + current_leaf_pos;
                        let piece_end_global = piece_start_global + piece.length as usize;
                        current_leaf_pos += piece.length as usize;

                        if piece_end_global <= start || piece_start_global >= end {
                            // Piece is completely outside deletion range - keep it
                            new_pieces.push(*piece);
                        } else if piece_start_global >= start && piece_end_global <= end {
                            // Piece is completely within deletion range - skip it
                            continue;
                        } else {
                            // Piece is partially overlapping - split it
                            if piece_start_global < start {
                                // Left part survives
                                let split_pos = start - piece_start_global;
                                let (left, _) = piece.split_at(split_pos);
                                new_pieces.push(left);
                            }

                            if piece_end_global > end {
                                // Right part survives
                                let split_pos = end - piece_start_global;
                                let (_, right) = piece.split_at(split_pos);
                                new_pieces.push(right);
                            }
                        }
                    }

                    leaf.pieces = new_pieces;

                    // Check if leaf needs merging after deletion
                    if leaf.should_merge() {
                        self.merge_leaf_if_needed(leaf_ptr);
                    }
                }
            }
        }

        // Trigger rebalancing after deletion
        self.check_and_rebalance();
    }

    fn collect_leaves_in_range(
        &self,
        start: usize,
        end: usize,
        leaves: &mut Vec<(NodePtr, usize, usize)>,
        global_offset: usize,
    ) -> usize {
        unsafe {
            let mut current_offset = global_offset;
            match &*self.root {
                Node::Internal(internal) => {
                    for i in 0..internal.num_children {
                        if let Some(_child) = internal.children[i] {
                            let child_bytes = internal.byte_counts[i] as usize;
                            let child_start = current_offset;
                            let child_end = current_offset + child_bytes;

                            // If this child overlaps with deletion range, process it
                            if child_end > start && child_start < end {
                                current_offset += self.collect_leaves_in_range(
                                    start,
                                    end,
                                    leaves,
                                    current_offset,
                                );
                            } else {
                                current_offset += child_bytes;
                            }
                        }
                    }
                }
                Node::Leaf(leaf) => {
                    let leaf_bytes = leaf.total_bytes() as usize;
                    if current_offset + leaf_bytes > start && current_offset < end {
                        leaves.push((self.root, current_offset, current_offset + leaf_bytes));
                    }
                    current_offset += leaf_bytes;
                }
            }
            current_offset - global_offset
        }
    }

    fn merge_leaf_if_needed(&mut self, leaf_ptr: NodePtr) {
        unsafe {
            if let Node::Leaf(leaf) = &mut *leaf_ptr {
                if leaf.total_bytes() > crate::core::constants::MIN_LEAF_SIZE as u64 {
                    return;
                }

                // Try to merge with next leaf if possible
                if let Some(next_ptr) = leaf.next {
                    if let Node::Leaf(next_leaf) = &mut *next_ptr {
                        let combined_bytes = leaf.total_bytes() + next_leaf.total_bytes();
                        if combined_bytes <= crate::core::constants::MAX_LEAF_SIZE as u64 {
                            // Merge the pieces
                            leaf.pieces.extend_from_slice(&next_leaf.pieces);
                            leaf.next = next_leaf.next;

                            // Update next leaf's previous pointer if it exists
                            if let Some(next_next_ptr) = next_leaf.next {
                                if let Node::Leaf(next_next_leaf) = &mut *next_next_ptr {
                                    next_next_leaf.prev = Some(leaf_ptr);
                                }
                            }

                            // Free the merged leaf
                            let _ = Box::from_raw(next_ptr);
                        }
                    }
                }
            }
        }
    }

    pub fn get_text(
        &self,
        range: std::ops::Range<usize>,
    ) -> Result<String, crate::core::buffer::Error> {
        if range.start > range.end || range.end > self.total_bytes as usize {
            return Err(crate::core::buffer::Error::OutOfBounds {
                pos: range.end,
                max: self.total_bytes,
            });
        }

        let mut result = Vec::new();
        let mut current_global_pos = 0;
        let mut collected_bytes = 0;

        self.traverse_leaves(|leaf| {
            for piece in &leaf.pieces {
                let piece_start = current_global_pos;
                let piece_end = piece_start + piece.length as usize;
                current_global_pos = piece_end;

                if piece_end <= range.start || piece_start >= range.end {
                    continue;
                }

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
                    _ => &[],
                };

                result.extend_from_slice(slice);
                collected_bytes += slice.len();

                if collected_bytes >= range.end - range.start {
                    break;
                }
            }
        });

        String::from_utf8(result).map_err(|_| crate::core::buffer::Error::InvalidUtf8)
    }
    fn insert_into_tree(&mut self, pos: usize, piece: Piece) {
        unsafe {
            let (leaf_ptr, _offset_in_leaf) = self.find_leaf(pos);

            if let Node::Leaf(leaf) = &mut *leaf_ptr {
                let mut current_pos = 0;
                let mut found_insertion_point = false;

                for i in 0..leaf.pieces.len() {
                    let piece_len = leaf.pieces[i].length as usize;

                    if current_pos + piece_len >= pos {
                        // Found the insertion point
                        let split_pos = pos - current_pos;
                        let (left, right) = leaf.pieces[i].split_at(split_pos);

                        leaf.pieces[i] = left;
                        if !right.is_empty() {
                            leaf.pieces.insert(i + 1, piece);
                            leaf.pieces.insert(i + 2, right);
                        } else {
                            leaf.pieces.insert(i + 1, piece);
                        }
                        found_insertion_point = true;
                        break;
                    }
                    current_pos += piece_len;
                }

                // If we didn't find a specific position, append to the end
                if !found_insertion_point && pos >= current_pos {
                    leaf.pieces.push(piece);
                }

                // Check if leaf needs splitting
                if leaf.should_split() {
                    self.split_leaf(leaf_ptr);
                }
            }
        }
    }

    fn find_leaf(&self, pos: usize) -> (NodePtr, usize) {
        unsafe {
            let mut current_node = self.root;
            let mut current_pos = pos;

            loop {
                match &*current_node {
                    Node::Internal(internal) => {
                        let (child_index, accumulated_bytes) =
                            internal.find_child(current_pos as u64);
                        current_node = internal.children[child_index].unwrap();
                        current_pos -= accumulated_bytes as usize;
                    }
                    Node::Leaf(_) => {
                        return (current_node, current_pos);
                    }
                }
            }
        }
    }

    fn split_leaf(&mut self, leaf_ptr: NodePtr) {
        unsafe {
            if let Node::Leaf(leaf) = &mut *leaf_ptr {
                if leaf.pieces.len() < 2 {
                    return;
                }

                // Find split point that respects piece boundaries
                let mut split_index = 0;
                let mut current_bytes = 0;
                let target_bytes = leaf.total_bytes() / 2;

                for (i, piece) in leaf.pieces.iter().enumerate() {
                    current_bytes += piece.length as u64;
                    if current_bytes >= target_bytes {
                        split_index = i + 1;
                        break;
                    }
                }

                if split_index == 0 || split_index >= leaf.pieces.len() {
                    return;
                }

                // Split pieces
                let right_pieces = leaf.pieces.split_off(split_index);

                // Create new leaf - FIXED: Use Node::Leaf instead of direct LeafNode
                let mut right_leaf = LeafNode::new();
                right_leaf.pieces = right_pieces;
                right_leaf.next = leaf.next;

                let right_ptr = Box::into_raw(Box::new(Node::Leaf(right_leaf)));

                // Update linked list - FIXED: Correct type handling
                if let Some(next_ptr) = leaf.next {
                    if let Node::Leaf(next_leaf) = &mut *next_ptr {
                        next_leaf.prev = Some(right_ptr);
                    }
                }

                leaf.next = Some(right_ptr);

                if self.root == leaf_ptr {
                    self.create_new_root(leaf_ptr, right_ptr);
                }
            }
        }
    }

    fn create_new_root(&mut self, left_child: NodePtr, right_child: NodePtr) {
        let mut internal = crate::tree::node::InternalNode::new();

        // Calculate byte counts
        let left_bytes = unsafe {
            if let Node::Leaf(leaf) = &*left_child {
                leaf.total_bytes()
            } else if let Node::Internal(internal) = &*left_child {
                internal.byte_counts.iter().sum()
            } else {
                0
            }
        };

        let right_bytes = unsafe {
            if let Node::Leaf(leaf) = &*right_child {
                leaf.total_bytes()
            } else if let Node::Internal(internal) = &*right_child {
                internal.byte_counts.iter().sum()
            } else {
                0
            }
        };

        internal.children[0] = Some(left_child);
        internal.children[1] = Some(right_child);
        internal.num_children = 2;
        internal.byte_counts[0] = left_bytes;
        internal.byte_counts[1] = right_bytes;

        let new_root = Box::into_raw(Box::new(Node::Internal(internal)));

        // Update the old root pointers if they were leaves
        unsafe {
            if let Node::Leaf(_leaf) = &mut *left_child {
                // No change needed for leaf structure
            }
        }

        self.root = new_root;
    }

    pub fn to_string(&self) -> Result<String, crate::core::buffer::Error> {
        let mut result = Vec::new();
        self.traverse_leaves(|leaf| {
            for piece in &leaf.pieces {
                let slice = match piece.buffer_id {
                    0 => &self.original_buffer[piece.start as usize..piece.end()],
                    1 => &self.add_buffer[piece.start as usize..piece.end()],
                    _ => &[],
                };
                result.extend_from_slice(slice);
            }
        });

        String::from_utf8(result).map_err(|_| crate::core::buffer::Error::InvalidUtf8)
    }

    fn traverse_leaves<F>(&self, mut callback: F)
    where
        F: FnMut(&LeafNode),
    {
        unsafe {
            let mut stack = vec![self.root];

            while let Some(node_ptr) = stack.pop() {
                match &*node_ptr {
                    Node::Internal(internal) => {
                        // Push children in reverse order for correct traversal
                        for i in (0..internal.num_children).rev() {
                            if let Some(child) = internal.children[i] {
                                stack.push(child);
                            }
                        }
                    }
                    Node::Leaf(leaf) => {
                        callback(leaf);
                    }
                }
            }
        }
    }

    pub fn total_bytes(&self) -> u64 {
        self.total_bytes
    }

    pub fn total_lines(&self) -> u64 {
        self.total_lines
    }

    //inernal operation or under the hood operation
    fn check_and_rebalance(&mut self) {
        unsafe {
            let _rebalanced = self.rebalance_node(self.root, None);
        }
    }

    unsafe fn rebalance_node(&mut self, node_ptr: NodePtr, parent_ptr: Option<NodePtr>) -> bool {
        match &mut *node_ptr {
            Node::Internal(internal) => {
                let mut needs_rebalance = false;

                // First rebalance children
                for i in 0..internal.num_children {
                    if let Some(child) = internal.children[i] {
                        if self.rebalance_node(child, Some(node_ptr)) {
                            needs_rebalance = true;
                        }
                    }
                }

                // Then rebalance this node if needed
                if needs_rebalance || internal.should_rebalance() {
                    self.rebalance_internal_node(node_ptr, parent_ptr);
                    return true;
                }

                false
            }
            Node::Leaf(_leaf) => {
                // Leaf rebalancing is handled by merge_leaf_if_needed
                false
            }
        }
    }

    unsafe fn rebalance_internal_node(
        &mut self,
        internal_ptr: NodePtr,
        parent_ptr: Option<NodePtr>,
    ) {
        if let Node::Internal(internal) = &mut *internal_ptr {
            if internal.num_children < crate::core::constants::MIN_CHILDREN {
                // Try to borrow from siblings or merge
                self.handle_underflow(internal_ptr, parent_ptr);
            } else if internal.num_children > crate::core::constants::MAX_CHILDREN {
                // Split the internal node
                self.split_internal_node(internal_ptr, parent_ptr);
            }
        }
    }

    unsafe fn handle_underflow(&mut self, internal_ptr: NodePtr, parent_ptr: Option<NodePtr>) {
        if let (Node::Internal(_internal), Some(parent_ptr)) = (&mut *internal_ptr, parent_ptr) {
            // Change 'internal' to '_internal' since we don't use it directly
            if let Node::Internal(parent) = &*parent_ptr {
                let child_index = parent.find_child_index(internal_ptr);

                if child_index == usize::MAX {
                    return; // Should not happen in valid tree
                }
                // Try left sibling
                if child_index > 0 {
                    if let Some(left_sibling_ptr) = parent.children[child_index - 1] {
                        if let Node::Internal(left_sibling) = &mut *left_sibling_ptr {
                            if left_sibling.num_children > crate::core::constants::MIN_CHILDREN {
                                self.borrow_from_left(
                                    internal_ptr,
                                    left_sibling_ptr,
                                    parent_ptr,
                                    child_index,
                                );
                                return;
                            }
                        }
                    }
                }

                // Try right sibling
                if child_index < parent.num_children - 1 {
                    if let Some(right_sibling_ptr) = parent.children[child_index + 1] {
                        if let Node::Internal(right_sibling) = &mut *right_sibling_ptr {
                            if right_sibling.num_children > crate::core::constants::MIN_CHILDREN {
                                self.borrow_from_right(
                                    internal_ptr,
                                    right_sibling_ptr,
                                    parent_ptr,
                                    child_index,
                                );
                                return;
                            }
                        }
                    }
                }

                // If can't borrow, merge with sibling
                if child_index > 0 {
                    // Merge with left sibling
                    if let Some(left_sibling_ptr) = parent.children[child_index - 1] {
                        self.merge_internal_nodes(
                            left_sibling_ptr,
                            internal_ptr,
                            parent_ptr,
                            child_index,
                        );
                    }
                } else if child_index < parent.num_children - 1 {
                    // Merge with right sibling
                    if let Some(right_sibling_ptr) = parent.children[child_index + 1] {
                        self.merge_internal_nodes(
                            internal_ptr,
                            right_sibling_ptr,
                            parent_ptr,
                            child_index,
                        );
                    }
                }
            }
        }
    }

    unsafe fn borrow_from_left(
        &mut self,
        node_ptr: NodePtr,
        left_sibling_ptr: NodePtr,
        parent_ptr: NodePtr,
        child_index: usize,
    ) {
        if let (Node::Internal(node), Node::Internal(left_sibling), Node::Internal(parent)) =
            (&mut *node_ptr, &mut *left_sibling_ptr, &mut *parent_ptr)
        {
            // Move last child from left sibling to beginning of current node
            let borrowed_child = left_sibling.children[left_sibling.num_children - 1].take();
            let borrowed_bytes = left_sibling.byte_counts[left_sibling.num_children - 1];

            if let Some(child) = borrowed_child {
                // Shift current children right
                for i in (0..node.num_children).rev() {
                    node.children[i + 1] = node.children[i];
                    node.byte_counts[i + 1] = node.byte_counts[i];
                }

                node.children[0] = Some(child);
                node.byte_counts[0] = borrowed_bytes;
                node.num_children += 1;
                left_sibling.num_children -= 1;

                // Update parent byte counts
                parent.byte_counts[child_index - 1] = left_sibling.total_bytes();
                parent.byte_counts[child_index] = node.total_bytes();
            }
        }
    }

    unsafe fn borrow_from_right(
        &mut self,
        node_ptr: NodePtr,
        right_sibling_ptr: NodePtr,
        parent_ptr: NodePtr,
        child_index: usize,
    ) {
        if let (Node::Internal(node), Node::Internal(right_sibling), Node::Internal(parent)) =
            (&mut *node_ptr, &mut *right_sibling_ptr, &mut *parent_ptr)
        {
            // Move first child from right sibling to end of current node
            let borrowed_child = right_sibling.children[0].take();
            let borrowed_bytes = right_sibling.byte_counts[0];

            if let Some(child) = borrowed_child {
                node.children[node.num_children] = Some(child);
                node.byte_counts[node.num_children] = borrowed_bytes;
                node.num_children += 1;

                // Shift right sibling children left
                for i in 1..right_sibling.num_children {
                    right_sibling.children[i - 1] = right_sibling.children[i];
                    right_sibling.byte_counts[i - 1] = right_sibling.byte_counts[i];
                }
                right_sibling.children[right_sibling.num_children - 1] = None;
                right_sibling.num_children -= 1;

                // Update parent byte counts
                parent.byte_counts[child_index] = node.total_bytes();
                parent.byte_counts[child_index + 1] = right_sibling.total_bytes();
            }
        }
    }

    unsafe fn merge_internal_nodes(
        &mut self,
        left_ptr: NodePtr,
        right_ptr: NodePtr,
        parent_ptr: NodePtr,
        child_index: usize,
    ) {
        if let (Node::Internal(left), Node::Internal(right), Node::Internal(parent)) =
            (&mut *left_ptr, &mut *right_ptr, &mut *parent_ptr)
        {
            // Move all children from right to left
            for i in 0..right.num_children {
                left.children[left.num_children + i] = right.children[i];
                left.byte_counts[left.num_children + i] = right.byte_counts[i];
            }
            left.num_children += right.num_children;

            // Remove right node from parent
            for i in child_index..parent.num_children - 1 {
                parent.children[i] = parent.children[i + 1];
                parent.byte_counts[i] = parent.byte_counts[i + 1];
            }
            parent.children[parent.num_children - 1] = None;
            parent.num_children -= 1;

            // Update parent byte counts
            parent.byte_counts[child_index - 1] = left.total_bytes();

            // Free the right node
            let _ = Box::from_raw(right_ptr);

            // Check if parent needs rebalancing
            if parent.should_rebalance() {
                // Recursively rebalance parent
                let grandparent_ptr = self.find_parent(self.root, parent_ptr);
                self.rebalance_internal_node(parent_ptr, grandparent_ptr);
            }
        }
    }

    unsafe fn split_internal_node(&mut self, internal_ptr: NodePtr, parent_ptr: Option<NodePtr>) {
        if let Node::Internal(internal) = &mut *internal_ptr {
            let split_index = internal.num_children / 2;

            // Create new right node
            let mut right_internal = crate::tree::node::InternalNode::new();

            // Move half the children to right node
            for i in split_index..internal.num_children {
                right_internal.children[i - split_index] = internal.children[i];
                right_internal.byte_counts[i - split_index] = internal.byte_counts[i];
                internal.children[i] = None;
            }
            right_internal.num_children = internal.num_children - split_index;
            internal.num_children = split_index;

            let right_ptr = Box::into_raw(Box::new(Node::Internal(right_internal)));

            if let Some(parent_ptr) = parent_ptr {
                self.insert_into_internal_node(parent_ptr, right_ptr);
            } else {
                // This node was the root, create new root
                self.create_new_root(internal_ptr, right_ptr);
            }
        }
    }

    unsafe fn insert_into_internal_node(&mut self, parent_ptr: NodePtr, child_ptr: NodePtr) {
        if let Node::Internal(parent) = &mut *parent_ptr {
            let child_bytes = if let Node::Leaf(leaf) = &*child_ptr {
                leaf.total_bytes()
            } else if let Node::Internal(internal) = &*child_ptr {
                internal.total_bytes()
            } else {
                0
            };

            // Find insertion position based on byte counts
            let mut accumulated_bytes = 0;
            let mut insert_index = parent.num_children;

            for i in 0..parent.num_children {
                if accumulated_bytes >= child_bytes {
                    insert_index = i;
                    break;
                }
                accumulated_bytes += parent.byte_counts[i];
            }

            // Shift children to make space
            for i in (insert_index..parent.num_children).rev() {
                parent.children[i + 1] = parent.children[i];
                parent.byte_counts[i + 1] = parent.byte_counts[i];
            }

            parent.children[insert_index] = Some(child_ptr);
            parent.byte_counts[insert_index] = child_bytes;
            parent.num_children += 1;

            // Check if parent needs splitting
            if parent.should_split() {
                let grandparent_ptr = self.find_parent(self.root, parent_ptr);
                self.split_internal_node(parent_ptr, grandparent_ptr);
            }
        }
    }
    // Helper function to find parent of a node (needed for rebalancing)
    unsafe fn find_parent(&self, current: NodePtr, target: NodePtr) -> Option<NodePtr> {
        if current == target {
            return None; // Root has no parent
        }

        match &*current {
            Node::Internal(internal) => {
                for i in 0..internal.num_children {
                    if let Some(child) = internal.children[i] {
                        if child == target {
                            return Some(current);
                        }
                        if let Some(parent) = self.find_parent(child, target) {
                            return Some(parent);
                        }
                    }
                }
                None
            }
            Node::Leaf(_) => None,
        }
    }

    pub fn coalesce_pieces(&mut self) {
        unsafe {
            self.coalesce_tree(self.root);
        }
    }

    unsafe fn coalesce_tree(&mut self, node_ptr: NodePtr) {
        match &mut *node_ptr {
            Node::Internal(internal) => {
                // Recurse into children
                for i in 0..internal.num_children {
                    if let Some(child) = internal.children[i] {
                        self.coalesce_tree(child);
                    }
                }
            }
            Node::Leaf(leaf) => {
                self.coalesce_leaf_pieces(leaf);
            }
        }
    }

    fn coalesce_leaf_pieces(&mut self, leaf: &mut LeafNode) {
        if leaf.pieces.len() < 2 {
            return;
        }

        let mut new_pieces = Vec::new();
        let mut current_piece = leaf.pieces[0];

        for i in 1..leaf.pieces.len() {
            let next_piece = leaf.pieces[i];

            // Check if pieces can be merged:
            // 1. Same buffer
            // 2. Adjacent in buffer
            // 3. Not too large (avoid huge pieces)
            if current_piece.buffer_id == next_piece.buffer_id
                && current_piece.end() == next_piece.start as usize
                && current_piece.length + next_piece.length
                    <= crate::core::constants::MAX_PIECE_SIZE
            {
                // Merge pieces
                current_piece.length += next_piece.length;
            } else {
                // Cannot merge, push current and start new
                new_pieces.push(current_piece);
                current_piece = next_piece;
            }
        }

        // Push the last piece
        new_pieces.push(current_piece);

        // Only update if we actually reduced the number of pieces
        if new_pieces.len() < leaf.pieces.len() {
            leaf.pieces = new_pieces;
        }
    }

    /// Auto-coalesce after operations that might create fragmentation
    fn auto_coalesce_if_needed(&mut self) {
        // Coalesce if we have too many pieces relative to content
        let total_pieces = self.count_total_pieces();
        if total_pieces > self.total_bytes / 10 {
            self.coalesce_pieces();
        }
    }
}

impl Drop for BufferTree {
    fn drop(&mut self) {
        // Clean up tree memory recursively
        unsafe {
            self.free_tree(self.root);
        }
    }
}

impl BufferTree {
    unsafe fn free_tree(&mut self, node_ptr: NodePtr) {
        match &mut *node_ptr {
            Node::Internal(internal) => {
                for i in 0..internal.num_children {
                    if let Some(child) = internal.children[i] {
                        self.free_tree(child);
                    }
                }
                let _ = Box::from_raw(node_ptr);
            }
            Node::Leaf(leaf) => {
                // Free the linked list
                if let Some(next_ptr) = leaf.next {
                    self.free_tree(next_ptr as NodePtr);
                }
                let _ = Box::from_raw(node_ptr);
            }
        }
    }
}
