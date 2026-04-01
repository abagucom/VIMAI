macro_rules! aicoder_instruction_context {
    () => {
    fn build_text_request_payload(&self, request: &str) -> io::Result<String> {
        let mut sections = vec![request.to_string()];
        if !self.attachments.is_empty() {
            aicoder_log(&format!("Building payload with {} attachments", self.attachments.len()));
            let mut attachments_section = vec![CODER_TEXT_ATTACHMENTS_HEADER.to_string()];
            for attachment in &self.attachments {
                aicoder_log(&format!("Attachment: {}", self.display_path(attachment)));
                let content = fs::read_to_string(attachment)?;
                attachments_section.push(format!(
                    "{CODER_FILE_SECTION_PREFIX}{}{CODER_FILE_SECTION_SUFFIX}",
                    self.display_path(attachment)
                ));
                attachments_section.push(content);
            }
            sections.push(attachments_section.join(CODER_NEWLINE));
        }
        let payload = sections.join(format!("{CODER_NEWLINE}{CODER_NEWLINE}").as_str());
        aicoder_log(&format!("[build_text_request_payload] generated payload (first 100 chars): {:?}", payload.chars().take(100).collect::<String>()));
        Ok(payload)
    }

    fn build_request_body_with_copilot_instructions(
        &self,
        request_body: &str,
        context_paths: &[PathBuf],
    ) -> io::Result<String> {
        let instruction_section = self.render_copilot_instruction_section(context_paths)?;
        if instruction_section.is_empty() {
            return Ok(request_body.to_string());
        }
        Ok(format!(
            "{instruction_section}{CODER_NEWLINE}{CODER_NEWLINE}{request_body}"
        ))
    }

    fn render_copilot_instruction_section(&self, context_paths: &[PathBuf]) -> io::Result<String> {
        let instruction_files = self.load_copilot_instruction_files(context_paths)?;
        if instruction_files.is_empty() {
            return Ok(String::new());
        }

        let mut instruction_lines = vec![CODER_COPILOT_INSTRUCTIONS_HEADER.to_string()];
        for instruction in instruction_files {
            instruction_lines.push(format!(
                "{CODER_FILE_SECTION_PREFIX}{}{CODER_FILE_SECTION_SUFFIX}",
                instruction.relative_path
            ));
            instruction_lines.push(instruction.content);
        }
        Ok(instruction_lines.join(CODER_NEWLINE))
    }

    fn load_copilot_instruction_files(
        &self,
        context_paths: &[PathBuf],
    ) -> io::Result<Vec<CopilotInstructionFile>> {
        let instruction_roots = self.collect_instruction_roots(context_paths);
        let mut instruction_files = Vec::new();
        let mut seen_paths = BTreeSet::new();

        for instruction_root in instruction_roots {
            if let Some(instruction) = self.load_repository_copilot_instruction(&instruction_root)? {
                if seen_paths.insert(instruction.relative_path.clone()) {
                    instruction_files.push(instruction);
                }
            }

            let relative_context_paths = self.collect_instruction_context_paths(&instruction_root, context_paths)?;
            for instruction in self.load_path_copilot_instructions(&instruction_root, &relative_context_paths)? {
                if seen_paths.insert(instruction.relative_path.clone()) {
                    instruction_files.push(instruction);
                }
            }
        }
        aicoder_log(&format!(
            "[load_copilot_instruction_files] loaded {} instruction files",
            instruction_files.len()
        ));
        Ok(instruction_files)
    }

    fn collect_instruction_roots(&self, context_paths: &[PathBuf]) -> Vec<PathBuf> {
        let mut roots = BTreeSet::new();
        if context_paths.is_empty() {
            for root in self.effective_workspace_roots() {
                roots.insert(self.resolve_instruction_root(&root));
            }
        } else {
            for path in context_paths {
                roots.insert(self.resolve_instruction_root_for_context_path(path));
            }
        }

        let resolved_roots: Vec<PathBuf> = roots.into_iter().collect();
        aicoder_log(&format!(
            "[collect_instruction_roots] context_paths={:?}, roots={:?}",
            context_paths,
            resolved_roots
        ));
        resolved_roots
    }

    fn effective_workspace_roots(&self) -> Vec<PathBuf> {
        if self.roots.is_empty() {
            vec![self.cwd.clone()]
        } else {
            self.roots.clone()
        }
    }

    fn resolve_instruction_root_for_context_path(&self, context_path: &Path) -> PathBuf {
        let best_root = self
            .effective_workspace_roots()
            .into_iter()
            .filter(|root| context_path.starts_with(root))
            .max_by_key(|root| root.components().count());

        match best_root {
            Some(root) => self.resolve_instruction_root(&root),
            None => self.resolve_instruction_root(context_path),
        }
    }

    fn resolve_instruction_root(&self, candidate: &Path) -> PathBuf {
        let start = if candidate.is_file() {
            candidate.parent().unwrap_or(candidate)
        } else {
            candidate
        };

        for ancestor in start.ancestors() {
            if ancestor.join(CODER_REPOSITORY_INSTRUCTIONS_PATH).is_file()
                || ancestor.join(CODER_PATH_INSTRUCTIONS_DIR).is_dir()
                || ancestor.join(CODER_GIT_DIR_NAME).exists()
            {
                return ancestor.to_path_buf();
            }
        }

        start.to_path_buf()
    }

    fn load_repository_copilot_instruction(
        &self,
        instruction_root: &Path,
    ) -> io::Result<Option<CopilotInstructionFile>> {
        let instruction_path = instruction_root.join(CODER_REPOSITORY_INSTRUCTIONS_PATH);
        if !instruction_path.is_file() {
            aicoder_log(&format!(
                "[load_repository_copilot_instruction] no repository instruction at {:?}",
                instruction_path
            ));
            return Ok(None);
        }

        let content = fs::read_to_string(&instruction_path)?;
        let trimmed = content.trim();
        if trimmed.is_empty() {
            return Ok(None);
        }

        aicoder_log(&format!(
            "[load_repository_copilot_instruction] using {:?}",
            instruction_path
        ));
        Ok(Some(CopilotInstructionFile {
            relative_path: display_path_from_root(instruction_root, &instruction_path),
            content: trimmed.to_string(),
        }))
    }

    fn load_path_copilot_instructions(
        &self,
        instruction_root: &Path,
        relative_context_paths: &[String],
    ) -> io::Result<Vec<CopilotInstructionFile>> {
        if relative_context_paths.is_empty() {
            return Ok(Vec::new());
        }

        let instructions_root = instruction_root.join(CODER_PATH_INSTRUCTIONS_DIR);
        if !instructions_root.is_dir() {
            return Ok(Vec::new());
        }

        let mut instruction_paths = Vec::new();
        for entry in walkdir::WalkDir::new(&instructions_root) {
            let entry = entry.map_err(|error| io::Error::other(error.to_string()))?;
            if entry.file_type().is_file()
                && entry
                    .file_name()
                    .to_string_lossy()
                    .ends_with(CODER_PATH_INSTRUCTIONS_SUFFIX)
            {
                instruction_paths.push(entry.into_path());
            }
        }
        instruction_paths.sort();

        let mut matched_files = Vec::new();
        for instruction_path in instruction_paths {
            let parsed = parse_copilot_instruction_document(&fs::read_to_string(&instruction_path)?);
            if parsed.body.is_empty() {
                continue;
            }
            if parsed
                .frontmatter
                .exclude_agents
                .iter()
                .any(|agent| agent == CODER_CODING_AGENT_NAME)
            {
                aicoder_log(&format!(
                    "[load_path_copilot_instructions] skipping {} because excludeAgent matched {}",
                    self.display_path(&instruction_path),
                    CODER_CODING_AGENT_NAME
                ));
                continue;
            }
            if !matches_instruction_context_paths(
                &parsed.frontmatter.apply_to_patterns,
                &relative_context_paths,
            ) {
                continue;
            }
            aicoder_log(&format!(
                "[load_path_copilot_instructions] matched {} for {:?}",
                display_path_from_root(instruction_root, &instruction_path),
                relative_context_paths
            ));
            matched_files.push(CopilotInstructionFile {
                relative_path: display_path_from_root(instruction_root, &instruction_path),
                content: parsed.body,
            });
        }
        Ok(matched_files)
    }

    fn collect_instruction_context_paths(
        &self,
        instruction_root: &Path,
        context_paths: &[PathBuf],
    ) -> io::Result<Vec<String>> {
        let mut relative_paths = BTreeSet::new();
        for path in context_paths {
            let Ok(relative_path) = path.strip_prefix(instruction_root) else {
                continue;
            };
            let normalized_path = relative_path
                .to_string_lossy()
                .replace(CODER_WINDOWS_PATH_SEPARATOR, CODER_UNIX_PATH_SEPARATOR);
            if !normalized_path.is_empty() && normalized_path != CODER_EMPTY_DIR_COMPONENT {
                relative_paths.insert(normalized_path);
            }
        }
        Ok(relative_paths.into_iter().collect())
    }

    };
}
