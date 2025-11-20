use super::node::{Node, NodePtr};

pub fn find_leaf(root: NodePtr, byte_offset: u64) -> Option<*mut super::node::LeafNode> {
    if root.is_null() {
        return None;
    }

    unsafe {
        match &*root {
            Node::Internal(internal) => {
                let (child_idx, _) = internal.find_child(byte_offset);
                if let Some(child) = internal.children[child_idx] {
                    find_leaf(child, byte_offset)
                } else {
                    None
                }
            }
            Node::Leaf(_leaf) => Some(root as *mut _),
        }
    }
}
