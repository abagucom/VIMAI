macro_rules! aicoder_attachment_picker_and_rendering {
    () => {
    pub fn set_open_files(&mut self, files: Vec<PathBuf>) {
        self.open_files = files;
    }

    fn update_at_symbol_results(&mut self) {
        let mut results = Vec::new();
        let query_lc = self.at_symbol_query.trim().to_lowercase();

        if query_lc.is_empty() {
             
             results.push(AtSymbolEntry {
                 path: None,
                 is_dir: false,
                 display_name: "All open files".to_string(),
                 depth: 0,
             });

             
             let cwd = self.cwd.clone();
             self.append_at_symbol_entries(&cwd, 0, &mut results);
        } else {
            
            
            for f in &self.open_files {
                let path_str = self.display_path(f);
                if path_str.to_lowercase().contains(&query_lc) {
                    if !results.iter().any(|r: &AtSymbolEntry| r.display_name == path_str) {
                         results.push(AtSymbolEntry {
                            path: Some(f.clone()),
                            is_dir: false,
                            display_name: path_str,
                            depth: 0,
                        });
                    }
                }
            }

            
            let mut count = 0;
            let walker = walkdir::WalkDir::new(&self.cwd).into_iter();
            for entry in walker.filter_map(Result::ok) {
                if entry.file_type().is_file() {
                    let path = entry.path().strip_prefix(&self.cwd).unwrap_or(entry.path());
                    let path_str = path.to_string_lossy().to_string();
                    if path_str.to_lowercase().contains(&query_lc) {
                        if !results.iter().any(|r: &AtSymbolEntry| r.display_name == path_str) {
                            results.push(AtSymbolEntry {
                                path: Some(entry.path().to_path_buf()),
                                is_dir: false,
                                display_name: path_str,
                                depth: 0,
                            });
                            count += 1;
                        }
                    }
                }
                if count > 500 { break; } 
            }
        }

        self.at_symbol_results = results;
        if self.at_symbol_selected_idx >= self.at_symbol_results.len() {
            self.at_symbol_selected_idx = self.at_symbol_results.len().saturating_sub(1);
        }
    }

    fn append_at_symbol_entries(&self, root: &Path, depth: usize, results: &mut Vec<AtSymbolEntry>) {
        if results.len() >= 500 { return; }
        
        let Ok(entries) = fs::read_dir(root) else { return; };
        let mut items: Vec<_> = entries.filter_map(Result::ok).collect();
        items.sort_by(|a, b| {
            let a_is_dir = a.file_type().map(|ft| ft.is_dir()).unwrap_or(false);
            let b_is_dir = b.file_type().map(|ft| ft.is_dir()).unwrap_or(false);
            b_is_dir.cmp(&a_is_dir).then_with(|| a.file_name().cmp(&b.file_name()))
        });

        for entry in items {
            let path = entry.path();
            let file_type = entry.file_type().ok();
            let is_dir = file_type.as_ref().map(|ft| ft.is_dir()).unwrap_or(false);
            let name = entry.file_name().to_string_lossy().to_string();
            
            results.push(AtSymbolEntry {
                path: Some(path.clone()),
                is_dir,
                display_name: name,
                depth,
            });

            if is_dir && self.at_symbol_expanded.contains(&path) {
                self.append_at_symbol_entries(&path, depth + 1, results);
            }
            if results.len() >= 500 { break; }
        }
    }

    fn render_block(
        &self,
        lines: &mut Vec<Line<'static>>,
        block_lines: &[&str],
        block_prefix: Option<&str>,
        is_response: bool,
        is_request: bool,
        wrap_width: usize,
    ) {
        let full_block_text = block_lines.join("\n");
        if self.markdown_parsed {
            let parsed = tui_markdown::from_str(&full_block_text);
            if parsed.lines.is_empty() && !full_block_text.is_empty() {
                self.render_raw_block(lines, block_lines, block_prefix, is_request, wrap_width);
            } else {
                for (line_idx, line) in parsed.lines.into_iter().enumerate() {
                    let mut our_spans = Vec::new();
                    if line_idx == 0 {
                        if let Some(p) = block_prefix {
                            let color = if is_response { Color::Cyan } else { Color::Blue };
                            our_spans.push(Span::styled(p.to_string(), Style::default().fg(color).add_modifier(Modifier::BOLD)));
                        }
                    } else if block_prefix.is_some() {
                        our_spans.push(Span::from("          "));
                    }
                    
                    for s in line.spans {
                        let content = s.content.to_string();
                        if is_response {
                            our_spans.push(Span::styled(content, Style::default().fg(Color::Reset)));
                        } else {
                            our_spans.push(Span::from(content));
                        }
                    }
                    
                    if our_spans.is_empty() || (our_spans.len() == 1 && our_spans[0].content.trim().is_empty() && block_prefix.is_none()) {
                        lines.push(Line::from(""));
                    } else {
                        let l = Line::from(our_spans);
                        for wrapped in wrap_styled_line(l, wrap_width) {
                            lines.push(wrapped);
                        }
                    }
                }
            }
        } else {
            self.render_raw_block(lines, block_lines, block_prefix, is_request, wrap_width);
        }
    }

    fn render_raw_block(
        &self,
        lines: &mut Vec<Line<'static>>,
        block_lines: &[&str],
        block_prefix: Option<&str>,
        is_request: bool,
        wrap_width: usize,
    ) {
        for (j, body) in block_lines.iter().enumerate() {
            let mut line_to_wrap = String::new();
            if j == 0 {
                if is_request {
                    line_to_wrap.push_str(CODER_REQUEST_PREFIX);
                } else if let Some(p) = block_prefix {
                    line_to_wrap.push_str(p);
                }
            } else {
                if is_request || block_prefix.is_some() {
                    line_to_wrap.push_str("          ");
                }
            }
            line_to_wrap.push_str(body);
            for wrapped in wrap_text_to_lines(&line_to_wrap, wrap_width) {
                lines.push(Line::from(wrapped));
            }
        }
    }
    };
}
