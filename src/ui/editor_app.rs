use crate::core::buffer_tree::BufferTree;
use eframe::egui;
use rfd::FileDialog;
use std::path::PathBuf;

pub struct EditorApp {
    buffer: BufferTree,
    cursor_position: usize,
    text_cache: String,
    needs_refresh: bool,
    file_path: Option<PathBuf>,
    is_modified: bool,
}

impl Default for EditorApp {
    fn default() -> Self {
        Self {
            buffer: BufferTree::new(),
            cursor_position: 0,
            text_cache: String::new(),
            needs_refresh: true,
            file_path: None,
            is_modified: false,
        }
    }
}

impl EditorApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::setup_fonts(&cc.egui_ctx);
        Self::default()
    }

    fn setup_fonts(ctx: &egui::Context) {
        ctx.set_visuals(egui::Visuals::dark());
    }

    fn refresh_text_cache(&mut self) {
        if self.needs_refresh {
            self.text_cache = self.buffer.to_string().unwrap_or_default();
            self.needs_refresh = false;
        }
    }

    // FILE OPERATIONS
    pub fn load_file(&mut self) {
        if let Some(path) = FileDialog::new().pick_file() {
            // Show loading message
            self.text_cache = format!("📥 Loading file: {}...", path.display());
            self.needs_refresh = true;

            match self.load_file_from_path(&path) {
                Ok(()) => {
                    self.file_path = Some(path);
                    self.is_modified = false;
                    self.cursor_position = 0;
                    self.needs_refresh = true;
                    println!(
                        "✅ File loaded successfully - {} lines, {} bytes",
                        self.buffer.total_lines(),
                        self.buffer.total_bytes()
                    );
                }
                Err(e) => {
                    eprintln!("❌ Failed to load file: {}", e);
                    self.text_cache = format!("❌ Error loading file: {}", e);
                    self.needs_refresh = true;
                }
            }
        }
    }

    fn load_file_from_path(&mut self, path: &PathBuf) -> Result<(), String> {
        let content =
            std::fs::read_to_string(path).map_err(|e| format!("Failed to read file: {}", e))?;

        // Clear current buffer and load new content
        self.buffer = BufferTree::new();
        self.buffer
            .insert(0, &content)
            .map_err(|e| format!("Failed to insert content into buffer: {}", e))?;

        Ok(())
    }

    pub fn save_file(&mut self) {
        if let Some(path) = &self.file_path {
            match self.save_file_to_path(path) {
                Ok(()) => {
                    self.is_modified = false;
                    println!("✅ File saved successfully");
                }
                Err(e) => {
                    eprintln!("❌ Failed to save file: {}", e);
                }
            }
        } else {
            self.save_file_as();
        }
    }

    pub fn save_file_as(&mut self) {
        if let Some(path) = FileDialog::new().save_file() {
            match self.save_file_to_path(&path) {
                Ok(()) => {
                    self.file_path = Some(path);
                    self.is_modified = false;
                    println!("✅ File saved successfully");
                }
                Err(e) => {
                    eprintln!("❌ Failed to save file: {}", e);
                }
            }
        }
    }

    fn save_file_to_path(&self, path: &PathBuf) -> Result<(), String> {
        let content = self
            .buffer
            .to_string()
            .map_err(|e| format!("Failed to get buffer content: {}", e))?;

        std::fs::write(path, content).map_err(|e| format!("Failed to write file: {}", e))?;

        Ok(())
    }

    // EDITING METHODS
    pub fn insert_char(&mut self, c: char) {
        if c.is_control() && c != '\n' {
            return;
        }

        println!("INSERT at {}: '{}'", self.cursor_position, c);

        if let Err(e) = self.buffer.insert(self.cursor_position, &c.to_string()) {
            eprintln!("Insert error: {}", e);
            return;
        }

        self.cursor_position += c.len_utf8();
        self.needs_refresh = true;
        self.is_modified = true;
    }

    pub fn delete_char(&mut self) {
        if self.cursor_position > 0 {
            println!("DELETE at {}", self.cursor_position);

            if let Err(e) = self
                .buffer
                .delete(self.cursor_position - 1..self.cursor_position)
            {
                eprintln!("Delete error: {}", e);
                return;
            }

            self.cursor_position -= 1;
            self.needs_refresh = true;
            self.is_modified = true;
        }
    }

    pub fn move_cursor_left(&mut self) {
        if self.cursor_position > 0 {
            self.cursor_position -= 1;
        }
    }

    pub fn move_cursor_right(&mut self) {
        if self.cursor_position < self.buffer.total_bytes() as usize {
            self.cursor_position += 1;
        }
    }

    pub fn handle_key_event(&mut self, event: &egui::Event) {
        if let egui::Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } = event
        {
            println!("KEY: {:?} with {:?}", key, modifiers);

            match key {
                egui::Key::ArrowLeft => self.move_cursor_left(),
                egui::Key::ArrowRight => self.move_cursor_right(),
                egui::Key::Backspace => self.delete_char(),
                egui::Key::Enter => self.insert_char('\n'),

                // Ctrl+S for save
                egui::Key::S if modifiers.ctrl => self.save_file(),

                // Ctrl+O for open
                egui::Key::O if modifiers.ctrl => self.load_file(),

                _ => {}
            }
        }
    }

    // UI RENDERING
    fn render_editor(&mut self, ui: &mut egui::Ui) {
        // Top toolbar
        egui::TopBottomPanel::top("toolbar").show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                // File operations
                if ui.button("📁 Open").clicked() {
                    self.load_file();
                }

                if ui.button("💾 Save").clicked() {
                    self.save_file();
                }

                if ui.button("💾 Save As").clicked() {
                    self.save_file_as();
                }

                ui.separator();

                // File info
                let file_info = if let Some(path) = &self.file_path {
                    format!("📄 {}", path.display())
                } else {
                    "📄 No file loaded".to_string()
                };
                ui.label(file_info);

                ui.separator();

                // BufferTree statistics
                let pieces = self.buffer.count_total_pieces();
                let tree_info = format!(
                    "📊 Cursor: {} | Lines: {} | Bytes: {} | Pieces: {}",
                    self.cursor_position,
                    self.buffer.total_lines(),
                    self.buffer.total_bytes(),
                    pieces
                );
                ui.label(tree_info);

                // Modified indicator
                if self.is_modified {
                    ui.label("● Modified");
                }
            });
        });

        // Main text area with virtual rendering
        egui::CentralPanel::default().show_inside(ui, |ui| {
            let preview_text = self.get_preview_text();
            let is_large_file = self.buffer.total_lines() > 1000;

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let _response = ui.add(
                        egui::TextEdit::multiline(&mut preview_text.as_str())
                            .font(egui::TextStyle::Monospace)
                            .desired_rows(20)
                            .desired_width(f32::INFINITY)
                            .frame(true)
                            .interactive(!is_large_file), // Disable editing for large files
                    );

                    // Instructions and warnings
                    ui.separator();
                    ui.label("💡 Type to edit | Ctrl+O: Open | Ctrl+S: Save");
                    ui.label("📊 Using real BufferTree with piece table and B+ tree");

                    if is_large_file {
                        ui.colored_label(
                            egui::Color32::YELLOW,
                            "⚠️  Large file detected - editing disabled for performance",
                        );
                    }
                });
        });
    }

    fn get_preview_text(&self) -> String {
        if self.buffer.total_lines() > 1000 {
            // For large files, show only first 1000 lines
            match self
                .buffer
                .get_text(0..self.get_line_end_position(1000).unwrap_or(0))
            {
                Ok(text) => {
                    if text.len() > 50_000 {
                        format!(
                            "{}[...]\n\n💡 Large file: {} lines, {} bytes (showing first 1000 lines)",
                            &text[..50_000],
                            self.buffer.total_lines(),
                            self.buffer.total_bytes()
                        )
                    } else {
                        format!(
                            "{}\n\n💡 Large file: {} lines, {} bytes (showing first 1000 lines)",
                            text,
                            self.buffer.total_lines(),
                            self.buffer.total_bytes()
                        )
                    }
                }
                Err(_) => "Error loading file preview".to_string(),
            }
        } else {
            // For small files, show everything
            self.text_cache.clone()
        }
    }

    fn get_line_end_position(&self, line_number: u64) -> Option<usize> {
        let text = self.buffer.to_string().ok()?;
        let mut current_line = 0;
        let mut current_pos = 0;

        for (i, c) in text.char_indices() {
            if c == '\n' {
                current_line += 1;
                if current_line >= line_number {
                    return Some(i);
                }
            }
            current_pos = i;
        }
        Some(current_pos)
    }
}

impl eframe::App for EditorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Refresh cache if needed
        self.refresh_text_cache();

        // Handle keyboard input
        ctx.input(|i| {
            for event in &i.events {
                self.handle_key_event(event);

                if let egui::Event::Text(text) = event {
                    for c in text.chars() {
                        self.insert_char(c);
                    }
                }
            }
        });

        // Main UI
        egui::CentralPanel::default().show(ctx, |ui| {
            self.render_editor(ui);
        });
    }
}
