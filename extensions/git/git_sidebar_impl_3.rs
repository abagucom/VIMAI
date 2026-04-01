macro_rules! git_sidebar_impl_3 {
    () => {
    fn build_view(&self) -> GitView {
        let mut view = GitView::default();
        view.push_text(GIT_TITLE);

        if let Some(prompt) = &self.prompt {
            view.push_text(build_prompt_line(prompt));
        }

        for root in &self.roots {
            if let Some(repo) = self.repos.get(root).and_then(|r| r.as_ref()) {
                let search_prompt = self.prompt.as_ref()
                    .filter(|p| p.repo_path == *root && p.kind == GitPromptKind::SearchBranches);

                if search_prompt.is_some() {
                    view.push_text(format!("{GIT_BRANCHES_HEADER} - {}", display_repo_name(root)));
                    let search_query = search_prompt.as_ref().map(|p| p.value.to_lowercase());

                    let mut branches_to_show = repo.branches.iter().collect::<Vec<_>>();
                    if let Some(query) = &search_query {
                        branches_to_show.retain(|branch| branch.to_lowercase().contains(query));
                    }

                    if branches_to_show.is_empty() {
                        view.push_text("  No matching branches");
                    } else {
                        for branch in branches_to_show {
                            let index = view.items.len();
                            let label = if branch == &repo.branch {
                                format!("* {branch}")
                            } else {
                                branch.clone()
                            };
                            view.push_selectable(
                                GitSelectableItem::Branch(branch.clone(), root.clone()),
                                label,
                                self.selected == index,
                            );
                        }
                    }
                } else {
                    view.push_text(format!(
                        "{} {}",
                        GIT_REPO_PREFIX,
                        display_repo_name(root)
                    ));
                    view.push_text(format!(
                        "  {GIT_BRANCH_PREFIX}{}{}",
                        repo.branch,
                        build_remote_summary(repo.ahead, repo.behind)
                    ));
                    
                    view.push_text(format!("  {GIT_ACTIONS_HEADER}"));
                    for action in repo_actions() {
                        let index = view.items.len();
                        view.push_selectable(
                            GitSelectableItem::Action(action, root.clone()),
                            format!("    {}", action_label(action)),
                            self.selected == index,
                        );
                    }

                    if !repo.branches.is_empty() {
                        view.push_text(format!("  {GIT_BRANCHES_HEADER}"));
                        for branch in &repo.branches {
                            let index = view.items.len();
                            let label = if branch == &repo.branch {
                                format!("* {branch}")
                            } else {
                                branch.clone()
                            };
                            view.push_selectable(
                                GitSelectableItem::Branch(branch.clone(), root.clone()),
                                format!("    {label}"),
                                self.selected == index,
                            );
                        }
                    }

                    if !repo.staged.is_empty() {
                        view.push_text(format!("  {GIT_STAGED_HEADER}"));
                        for file in &repo.staged {
                            let index = view.items.len();
                            view.push_selectable(
                                GitSelectableItem::StagedFile(file.relative_path.clone(), root.clone()),
                                format!("    [{}] {}", file.status_code, file.relative_path),
                                self.selected == index,
                            );
                        }
                    }

                    if !repo.unstaged.is_empty() {
                        view.push_text(format!("  {GIT_UNSTAGED_HEADER}"));
                        for file in &repo.unstaged {
                            let index = view.items.len();
                            view.push_selectable(
                                GitSelectableItem::UnstagedFile(file.relative_path.clone(), root.clone()),
                                format!("    [{}] {}", file.status_code, file.relative_path),
                                self.selected == index,
                            );
                        }
                    }
                }
            } else {
                view.push_text(format!("{GIT_WORKSPACE_PREFIX}{}", root.display()));
                view.push_text(format!("  {GIT_NO_REPOSITORY_LINE}"));
                view.push_text(format!("  {GIT_ACTIONS_HEADER}"));
                for action in outside_repo_actions() {
                    let index = view.items.len();
                    view.push_selectable(
                        GitSelectableItem::Action(action, root.clone()),
                        format!("    {}", action_label(action)),
                        self.selected == index,
                    );
                }
            }
            view.push_text("");
        }

        view.push_text(GIT_DIFF_HEADER);
        match &self.diff_preview {
            Some(preview) => {
                view.push_text(format!("  {}", preview.title));
                for line in &preview.lines {
                    view.push_text(format!("  {line}"));
                }
            }
            None => view.push_text(GIT_EMPTY_DIFF),
        }

        view
    }
    };
}
