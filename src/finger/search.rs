use super::Finger;
use crate::tree::node::{Node, NodePtr};

/// Move finger by delta bytes (O(1) if local, O(log n) if jump)
pub fn finger_advance(finger: &mut Finger, delta: isize, tree: &Node) -> Result<(), &'static str> {
    let new_offset_in_leaf = finger.offset_in_leaf as isize + delta;

    unsafe {
        if let Some(leaf_ptr) = finger.leaf {
            if let Node::Leaf(leaf) = &*leaf_ptr {
                // FAST PATH: Still in current leaf?
                let leaf_bytes = leaf.total_bytes() as usize;
                if new_offset_in_leaf >= 0 && new_offset_in_leaf < leaf_bytes as isize {
                    // Just update offset - O(1)
                    finger.offset_in_leaf = new_offset_in_leaf as usize;
                    finger.global_offset = (finger.global_offset as isize + delta) as u64;
                    return Ok(());
                }

                // MEDIUM PATH: Move to adjacent leaf?
                if new_offset_in_leaf < 0 {
                    if let Some(prev_ptr) = leaf.prev {
                        if let Node::Leaf(prev_leaf) = &*prev_ptr {
                            // Move to previous leaf
                            let prev_size = prev_leaf.total_bytes() as usize;
                            finger.leaf = Some(prev_ptr);
                            finger.offset_in_leaf =
                                (prev_size as isize + new_offset_in_leaf) as usize;
                            finger.global_offset = (finger.global_offset as isize + delta) as u64;
                            finger.leaf_id = prev_ptr as u64;
                            return Ok(());
                        }
                    }
                } else {
                    if let Some(next_ptr) = leaf.next {
                        if let Node::Leaf(_next_leaf) = &*next_ptr {
                            // Move to next leaf
                            finger.leaf = Some(next_ptr);
                            finger.offset_in_leaf =
                                (new_offset_in_leaf - leaf_bytes as isize) as usize;
                            finger.global_offset = (finger.global_offset as isize + delta) as u64;
                            finger.leaf_id = next_ptr as u64;
                            return Ok(());
                        }
                    }
                }
            }
        }

        // SLOW PATH: Need full tree traversal - O(log n)
        let target = (finger.global_offset as isize + delta) as usize;
        tree_seek(finger, target, tree)
    }
}

/// Traverse tree to find position (O(log n))
pub fn tree_seek(finger: &mut Finger, byte_offset: usize, tree: &Node) -> Result<(), &'static str> {
    // For now, simple implementation - we'll need the full tree structure

    // Temporary: just reset to start
    if let Node::Leaf(leaf) = tree {
        finger.leaf = Some(tree as *const Node as NodePtr);
        finger.offset_in_leaf = byte_offset.min(leaf.total_bytes() as usize);
        finger.global_offset = byte_offset as u64;
        finger.leaf_id = tree as *const Node as u64;
    }

    Ok(())
}
