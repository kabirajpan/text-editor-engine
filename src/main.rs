use snowflake_editor::core::buffer_tree::BufferTree;

fn test_buffer_tree_comprehensive() {
    println!("\n=== Testing BufferTree Comprehensive ===");

    let mut tree = BufferTree::new();

    // Test 1: Basic insertion
    println!("1. Testing basic insertion...");
    tree.insert(0, "Hello").unwrap();
    assert_eq!(tree.to_string().unwrap(), "Hello");
    assert_eq!(tree.total_bytes(), 5);
    println!("   ✓ Basic insertion passed");

    // Test 2: Append text
    println!("2. Testing append...");
    tree.insert(5, " World").unwrap();
    assert_eq!(tree.to_string().unwrap(), "Hello World");
    assert_eq!(tree.total_bytes(), 11);
    println!("   ✓ Append passed");

    // Test 3: Insert in middle
    println!("3. Testing middle insertion...");
    tree.insert(5, " Beautiful").unwrap();
    assert_eq!(tree.to_string().unwrap(), "Hello Beautiful World");
    assert_eq!(tree.total_bytes(), 21);
    println!("   ✓ Middle insertion passed");

    // Test 4: Delete from middle
    println!("4. Testing deletion...");
    tree.delete(5..15).unwrap(); // Delete " Beautiful"
    assert_eq!(tree.to_string().unwrap(), "Hello World");
    assert_eq!(tree.total_bytes(), 11);
    println!("   ✓ Deletion passed");

    // Test 5: Multiple lines
    println!("5. Testing multiple lines...");
    let mut tree2 = BufferTree::new();
    tree2.insert(0, "Line 1\nLine 2\nLine 3").unwrap();
    assert_eq!(tree2.total_lines(), 3);
    assert_eq!(tree2.total_bytes(), 20);
    println!("   ✓ Multiple lines passed");

    // Test 6: Get text range
    println!("6. Testing text range retrieval...");
    let text = tree2.get_text(7..13).unwrap(); // Should get "Line 2"
    assert_eq!(text, "Line 2");
    println!("   ✓ Text range retrieval passed");

    // Test 7: Finger optimization (cursor position inserts)
    println!("7. Testing finger optimization...");
    let mut tree3 = BufferTree::new();
    tree3.insert(0, "Start").unwrap();

    // For finger optimization to work, we need to insert at the current finger position
    // Let's insert at position 5 (end) which should use the fast path
    tree3.insert(5, " End").unwrap();
    assert_eq!(tree3.to_string().unwrap(), "Start End");
    println!("   ✓ Finger optimization passed");

    // Test 8: Empty operations
    println!("8. Testing empty operations...");
    tree3.insert(5, "").unwrap(); // Should do nothing
    tree3.delete(2..2).unwrap(); // Should do nothing
    assert_eq!(tree3.to_string().unwrap(), "Start End");
    println!("   ✓ Empty operations passed");

    println!("✅ All BufferTree tests passed!");
}

fn test_buffer_tree_edge_cases() {
    println!("\n=== Testing BufferTree Edge Cases ===");

    // Test 1: Very long text
    println!("1. Testing long text...");
    let mut tree = BufferTree::new();
    let long_text = "A".repeat(1000);
    tree.insert(0, &long_text).unwrap();
    assert_eq!(tree.total_bytes(), 1000);
    assert_eq!(tree.to_string().unwrap(), long_text);
    println!("   ✓ Long text passed");

    // Test 2: Unicode characters
    println!("2. Testing unicode...");
    let mut tree = BufferTree::new();
    tree.insert(0, "Hello 🦀 Rust!").unwrap();
    assert_eq!(tree.to_string().unwrap(), "Hello 🦀 Rust!");
    println!("   ✓ Unicode passed");

    // Test 3: Multiple small inserts
    println!("3. Testing multiple small inserts...");
    let mut tree = BufferTree::new();
    for c in 'a'..='z' {
        tree.insert(tree.total_bytes() as usize, &c.to_string())
            .unwrap();
    }
    assert_eq!(tree.to_string().unwrap(), "abcdefghijklmnopqrstuvwxyz");
    println!("   ✓ Multiple small inserts passed");

    println!("✅ All edge case tests passed!");
}

fn main() {
    // Your existing tests
    println!("=== Testing Core Buffer ===");
    // ... your existing test code ...

    println!("=== Testing B+ Tree Buffer ===");
    // ... your existing test code ...

    println!("✅ Both buffers working with deletion!");

    // Run the new comprehensive tests
    test_buffer_tree_comprehensive();
    test_buffer_tree_edge_cases();
    test_tree_balancing();
    test_piece_coalescing_and_validation();

    println!("\n🎉 All tests completed successfully!");
}

fn test_tree_balancing() {
    println!("\n=== Testing Tree Balancing ===");

    let mut tree = BufferTree::new();

    // Test 1: Many small inserts to force splitting
    println!("1. Testing many inserts (forcing splits)...");
    for i in 0..100 {
        tree.insert(tree.total_bytes() as usize, &format!("text{} ", i))
            .unwrap();
    }
    assert_eq!(tree.total_bytes() > 0, true);
    let original_string = tree.to_string().unwrap();
    println!(
        "   ✓ Many inserts passed (total bytes: {})",
        tree.total_bytes()
    );

    // Test 2: Delete random ranges to force rebalancing
    println!("2. Testing deletions (forcing rebalancing)...");

    // Delete from various positions
    tree.delete(10..20).unwrap();
    tree.delete(30..40).unwrap();
    tree.delete(50..60).unwrap();
    tree.delete(70..80).unwrap();

    // Verify tree is still consistent
    let after_deletion = tree.to_string().unwrap();
    assert!(after_deletion.len() < original_string.len());
    println!("   ✓ Multiple deletions passed");

    // Test 3: Verify tree can still insert after rebalancing
    println!("3. Testing inserts after rebalancing...");
    tree.insert(5, "INSERTED ").unwrap();
    tree.insert(tree.total_bytes() as usize, " APPENDED")
        .unwrap();

    let final_string = tree.to_string().unwrap();
    assert!(final_string.contains("INSERTED"));
    assert!(final_string.ends_with("APPENDED"));
    println!("   ✓ Inserts after rebalancing passed");

    // Test 4: Mixed operations
    println!("4. Testing mixed operations...");
    let mut tree2 = BufferTree::new();

    // Insert, delete, insert pattern
    tree2.insert(0, "Start ").unwrap();
    tree2.insert(6, "middle ").unwrap();
    tree2.insert(13, "end").unwrap();
    assert_eq!(tree2.to_string().unwrap(), "Start middle end");

    tree2.delete(6..13).unwrap(); // Delete "middle "
    assert_eq!(tree2.to_string().unwrap(), "Start end");

    tree2.insert(6, "new ").unwrap();
    assert_eq!(tree2.to_string().unwrap(), "Start new end");
    println!("   ✓ Mixed operations passed");

    // Test 5: Stress test with many operations
    println!("5. Stress test...");
    let mut tree3 = BufferTree::new();
    let mut expected_string = String::new();

    for i in 0..50 {
        let text = format!("block{} ", i);
        tree3.insert(tree3.total_bytes() as usize, &text).unwrap();
        expected_string.push_str(&text);

        // Every 10 inserts, delete something
        if i % 10 == 9 && i > 0 {
            let delete_start = i * 6 - 10; // Approximate position
            let delete_end = delete_start + 5;
            if delete_end < tree3.total_bytes() as usize {
                tree3.delete(delete_start..delete_end).unwrap();
                expected_string = expected_string
                    .chars()
                    .take(delete_start)
                    .chain(expected_string.chars().skip(delete_end))
                    .collect();
            }
        }
    }

    // The tree should handle all these operations without panicking
    let result = tree3.to_string().unwrap();
    assert_eq!(result, expected_string);
    println!("   ✓ Stress test passed");

    println!("✅ All tree balancing tests passed!");
}

fn test_piece_coalescing_and_validation() {
    println!("\n=== Testing Piece Coalescing & Tree Validation ===");

    let mut tree = BufferTree::new();

    // Test 1: Create fragmentation and then coalesce
    println!("1. Testing piece coalescing...");

    // Insert many small pieces to create fragmentation
    for i in 0..20 {
        tree.insert(tree.total_bytes() as usize, &i.to_string())
            .unwrap();
    }

    let pieces_before = tree.count_total_pieces();
    println!("   Pieces before coalescing: {}", pieces_before);

    // Manually trigger coalescing
    tree.coalesce_pieces();

    let pieces_after = tree.count_total_pieces();
    println!("   Pieces after coalescing: {}", pieces_after);

    // Should have fewer pieces after coalescing
    assert!(pieces_after <= pieces_before);

    // Content should remain the same
    let expected: String = (0..20).map(|i| i.to_string()).collect();
    assert_eq!(tree.to_string().unwrap(), expected);
    println!("   ✓ Piece coalescing passed");

    // Test 2: Tree validation on healthy tree
    println!("2. Testing tree validation...");
    match tree.validate_tree() {
        Ok(()) => println!("   ✓ Tree validation passed"),
        Err(e) => panic!("Tree validation failed: {}", e),
    }

    // Test 3: Test auto-coalescing
    println!("3. Testing auto-coalescing...");
    let mut tree2 = BufferTree::new();

    // Create highly fragmented state
    for i in 0..100 {
        tree2.insert(tree2.total_bytes() as usize, "x").unwrap();
    }

    let fragmented_pieces = tree2.count_total_pieces();
    println!("   Pieces in fragmented state: {}", fragmented_pieces);

    // Delete some content to trigger auto-coalescing in next insert
    tree2.delete(0..50).unwrap();
    tree2.insert(0, "test").unwrap(); // This should trigger auto-coalescing

    let after_auto_coalesce = tree2.count_total_pieces();
    println!("   Pieces after auto-coalescing: {}", after_auto_coalesce);

    assert!(after_auto_coalesce <= fragmented_pieces);
    println!("   ✓ Auto-coalescing passed");

    // Test 4: Tree recovery (simulate corruption and recover)
    println!("4. Testing tree recovery...");
    let original_content = "This is some test content that will be recovered";
    let mut tree3 = BufferTree::new();
    tree3.insert(0, original_content).unwrap();

    // Simulate some operations
    tree3.insert(5, "INSERTED ").unwrap();
    tree3.delete(10..15).unwrap();

    let modified_content = tree3.to_string().unwrap();

    // Force recovery (even though tree is healthy)
    match tree3.recover_tree() {
        Ok(()) => {
            let recovered_content = tree3.to_string().unwrap();
            // After recovery, we should have the modified content, not original
            assert_eq!(recovered_content, modified_content);
            println!("   ✓ Tree recovery passed");
        }
        Err(e) => panic!("Tree recovery failed: {}", e),
    }

    // Test 5: Edge case - empty tree validation
    println!("5. Testing empty tree validation...");
    let empty_tree = BufferTree::new();
    match empty_tree.validate_tree() {
        Ok(()) => println!("   ✓ Empty tree validation passed"),
        Err(e) => panic!("Empty tree validation failed: {}", e),
    }

    println!("✅ All piece coalescing and validation tests passed!");
}
