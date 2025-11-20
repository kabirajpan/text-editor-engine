use crate::core::piece::Piece;
use crate::finger::Finger;
use crate::tree::node::Node; // Add this import

pub fn insert_at_finger(
    finger: &mut Finger,
    text: &str,
    add_buffer: &mut Vec<u8>,
    total_bytes: &mut u64,
    total_lines: &mut u64,
    _root: crate::tree::node::NodePtr, // Use full path
) -> Result<(), crate::core::buffer::Error> {
    if text.is_empty() {
        return Ok(());
    }

    let text_bytes = text.as_bytes();
    let new_lines = text_bytes.iter().filter(|&&b| b == b'\n').count() as u64;

    // Add to add_buffer
    let add_start = add_buffer.len();
    add_buffer.extend_from_slice(text_bytes);

    let new_piece = Piece::from_add_buffer(add_start, text_bytes.len());

    unsafe {
        // Use the correct field name from Finger struct
        if let Some(leaf_ptr) = finger.leaf {
            if let Node::Leaf(leaf) = &mut *leaf_ptr {
                // Calculate the actual position within the current leaf
                let leaf_start_global = finger.global_offset - finger.offset_in_leaf as u64;
                let pos_in_leaf = (finger.global_offset - leaf_start_global) as usize;

                let mut current_pos = 0;
                let mut insert_index = leaf.pieces.len(); // Default to append

                // Find the correct insertion point
                for (i, piece) in leaf.pieces.iter().enumerate() {
                    let piece_end = current_pos + piece.length as usize;

                    if current_pos <= pos_in_leaf && pos_in_leaf <= piece_end {
                        insert_index = i;
                        break;
                    }
                    current_pos = piece_end;
                }

                // If we found a piece to insert into/after
                if insert_index < leaf.pieces.len() {
                    let target_piece = &leaf.pieces[insert_index];
                    let split_pos = pos_in_leaf - current_pos;

                    if split_pos > 0 && split_pos < target_piece.length as usize {
                        // Split the piece and insert in between
                        let (left, right) = target_piece.split_at(split_pos);
                        leaf.pieces[insert_index] = left;
                        leaf.pieces.insert(insert_index + 1, new_piece);
                        if !right.is_empty() {
                            leaf.pieces.insert(insert_index + 2, right);
                        }
                    } else if split_pos == 0 {
                        // Insert at beginning of piece
                        leaf.pieces.insert(insert_index, new_piece);
                    } else {
                        // Insert at end of piece (or after)
                        leaf.pieces.insert(insert_index + 1, new_piece);
                    }
                } else {
                    // Append to the end
                    leaf.pieces.push(new_piece);
                }

                // Update finger position
                finger.global_offset += text_bytes.len() as u64;
                finger.offset_in_leaf += text_bytes.len();

                // Check if leaf needs splitting
                if leaf.should_split() {
                    // We need access to the tree to split, so we'll handle this in the calling code
                    // For now, we'll just return and let the caller handle splitting
                }
            }
        } else {
            // If no current leaf, this is an error state
            return Err(crate::core::buffer::Error::IOError(
                "Finger has no current leaf".to_string(),
            ));
        }
    }

    *total_bytes += text_bytes.len() as u64;
    *total_lines += new_lines;

    Ok(())
}
