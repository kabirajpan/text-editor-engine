use super::Finger;
use crate::tree::node::Node;

/// Check if finger cache is still valid
pub fn is_finger_valid(finger: &Finger, _tree: &Node) -> bool {
    // For now, simple check - just ensure leaf pointer is not null
    if let Some(leaf_ptr) = finger.leaf {
        !leaf_ptr.is_null()
    } else {
        false
    }
}

/// Invalidate finger cache (call after tree modifications)
pub fn invalidate_finger(finger: &mut Finger) {
    finger.leaf = None;
    finger.offset_in_leaf = 0;
    finger.global_offset = 0;
    finger.leaf_id = 0;
    finger.version += 1;
}
