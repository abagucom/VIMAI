use std::{collections::BTreeSet, time::Duration};

pub const GIT_AI_COMMIT_DEFAULT_MODEL: &str = "qwen3.5:0.8b";
pub const GIT_AI_COMMIT_TIMEOUT_SECS: u64 = 300;
pub const GIT_AI_REQUEST_PREFIX: &str = "request> ";
pub const GIT_AI_RESPONSE_PREFIX: &str = "response> ";
pub const GIT_AI_INFO_PREFIX: &str = "info> ";
pub const GIT_AI_ERROR_PREFIX: &str = "error> ";
pub const GIT_AI_REQUEST_HEADERS_LABEL: &str = "headers:";
pub const GIT_AI_REQUEST_PAYLOAD_LABEL: &str = "payload:";
pub const GIT_AI_REQUEST_PROMPT_LABEL: &str = "prompt:";
pub const GIT_AI_RESPONSE_BODY_LABEL: &str = "body:";
pub const GIT_AI_RESPONSE_MESSAGE_LABEL: &str = "message:";
pub const GIT_AI_COMMIT_HASH_LABEL: &str = "commit hash=";
pub const GIT_AI_STAGE_COMMAND_LABEL: &str = "git add --all";
pub const GIT_AI_DIFF_COMMAND_LABEL: &str = "git diff --cached --no-ext-diff";
pub const GIT_AI_COMMIT_COMMAND_LABEL: &str = "git commit -m";

pub const GIT_AI_COMMIT_CONFIG_ERROR: &str = "git: Ollama endpoint or model is not configured";
pub const GIT_AI_COMMIT_EMPTY_MESSAGE_ERROR: &str = "git: Ollama returned an empty commit message";
pub const GIT_NO_CHANGES_STATUS: &str = "git: no changes to commit";
pub const GIT_COMMIT_SUCCESS_PREFIX: &str = "git: committed ";
pub const GIT_NO_COMMITS_ERROR: &str = "git: repository has no commits";
pub const GIT_UNDO_INITIAL_COMMIT_ERROR: &str = "git: cannot undo the initial commit";
pub const GIT_NO_REMOTE_ERROR: &str = "git: no git remote configured";
pub const GIT_MAIN_OR_MASTER_MISSING_ERROR: &str = "git: neither remote main nor master branch exists";

const GIT_OLLAMA_CONTENT_TYPE: &str = "application/json";
const GIT_OLLAMA_RESPONSE_KEY: &str = "response";
const GIT_OLLAMA_MESSAGE_KEY: &str = "message";
const GIT_OLLAMA_CONTENT_KEY: &str = "content";
const GIT_OLLAMA_THINK_KEY: &str = "think";
const GIT_OLLAMA_THINKING_KEY: &str = "thinking";
const GIT_OLLAMA_REASONING_KEY: &str = "reasoning_content";
const GIT_OLLAMA_MODEL_KEY: &str = "model";
const GIT_OLLAMA_PROMPT_KEY: &str = "prompt";
const GIT_OLLAMA_STREAM_KEY: &str = "stream";
const GIT_OLLAMA_CHAT_SEGMENT: &str = "chat";
const GIT_OLLAMA_GENERATE_SEGMENT: &str = "generate";

const GIT_AI_COMMIT_PROMPT: &str = "Write a single concise git commit subject in imperative mood, maximum 72 characters, summarizing the staged diff below. Reply with only the commit subject. Do not use quotes, bullets, code fences, or extra commentary.";
const GIT_AI_COMMIT_PREFIX: &str = "commit message:";
const GIT_HEAD_REV_ARGS: [&str; 2] = ["rev-parse", "HEAD"];
const GIT_FETCH_HEAD_REV_ARGS: [&str; 2] = ["rev-parse", "FETCH_HEAD"];
const GIT_REMOTE_ARGS: [&str; 1] = ["remote"];
const GIT_BRANCH_SHOW_CURRENT_ARGS: [&str; 2] = ["branch", "--show-current"];
const GIT_COMMIT_COUNT_ARGS: [&str; 3] = ["rev-list", "--count", "HEAD"];
const GIT_GIT_ADD_ALL_ARGS: [&str; 2] = ["add", "--all"];
const GIT_GIT_DIFF_CACHED_ARGS: [&str; 3] = ["diff", "--cached", "--no-ext-diff"];
const GIT_MAIN_BRANCH: &str = "main";
const GIT_MASTER_BRANCH: &str = "master";
const GIT_BINARY_NAME: &str = "git";

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GitAiCommitConfig {
    pub endpoint: String,
    pub model: String,
    #[serde(default = "default_git_ai_commit_use_thinking_model")]
    pub use_thinking_model: bool,
    #[serde(default = "default_git_ai_commit_timeout_secs")]
    pub timeout_secs: u64,
}

#[derive(Clone, Copy)]
pub struct GitAutomationMessages<'a> {
    pub ai_commit_config_error: &'a str,
    pub ai_commit_empty_message_error: &'a str,
    pub no_commits_error: &'a str,
    pub undo_initial_commit_error: &'a str,
    pub no_remote_error: &'a str,
    pub main_or_master_missing_error: &'a str,
}

pub const GIT_AUTOMATION_MESSAGES: GitAutomationMessages<'static> = GitAutomationMessages {
    ai_commit_config_error: GIT_AI_COMMIT_CONFIG_ERROR,
    ai_commit_empty_message_error: GIT_AI_COMMIT_EMPTY_MESSAGE_ERROR,
    no_commits_error: GIT_NO_COMMITS_ERROR,
    undo_initial_commit_error: GIT_UNDO_INITIAL_COMMIT_ERROR,
    no_remote_error: GIT_NO_REMOTE_ERROR,
    main_or_master_missing_error: GIT_MAIN_OR_MASTER_MISSING_ERROR,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GitAiCommitLogKind {
    Request,
    Response,
    Info,
    Error,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GitUndoLastCommitMode {
    Soft,
    Mixed,
    Hard,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GitCommitAllResult {
    pub commit_messages: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GitRepositoryListResult {
    pub repositories: Vec<PathBuf>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GitFetchMergeResult {
    pub merged_targets: Vec<String>,
}

fn default_git_ai_commit_use_thinking_model() -> bool {
    false
}

fn default_git_ai_commit_timeout_secs() -> u64 {
    GIT_AI_COMMIT_TIMEOUT_SECS
}

impl Default for GitAiCommitConfig {
    fn default() -> Self {
        Self {
            endpoint: String::new(),
            model: String::new(),
            use_thinking_model: default_git_ai_commit_use_thinking_model(),
            timeout_secs: default_git_ai_commit_timeout_secs(),
        }
    }
}

pub fn git_ai_commit_log_prefix(kind: GitAiCommitLogKind) -> &'static str {
    match kind {
        GitAiCommitLogKind::Request => GIT_AI_REQUEST_PREFIX,
        GitAiCommitLogKind::Response => GIT_AI_RESPONSE_PREFIX,
        GitAiCommitLogKind::Info => GIT_AI_INFO_PREFIX,
        GitAiCommitLogKind::Error => GIT_AI_ERROR_PREFIX,
    }
}

pub fn commit_all_repositories(
    repo_roots: &BTreeSet<PathBuf>,
    ai_commit: &GitAiCommitConfig,
    log: Option<&dyn Fn(GitAiCommitLogKind, &str)>,
    messages: GitAutomationMessages<'_>,
) -> io::Result<GitCommitAllResult> {
    let mut commit_messages = Vec::new();
    for repo_root in repo_roots {
        log_git_action(
            log,
            GitAiCommitLogKind::Info,
            &format!("repo={} {}", repo_root.display(), GIT_AI_STAGE_COMMAND_LABEL),
        );
        run_git_command_result(repo_root, &GIT_GIT_ADD_ALL_ARGS)?;
        log_git_action(
            log,
            GitAiCommitLogKind::Info,
            &format!("repo={} {}", repo_root.display(), GIT_AI_DIFF_COMMAND_LABEL),
        );
        let diff = run_git_command_result(repo_root, &GIT_GIT_DIFF_CACHED_ARGS)?;
        if diff.trim().is_empty() {
            log_git_action(
                log,
                GitAiCommitLogKind::Info,
                &format!("skipped {} (no staged diff)", repo_root.display()),
            );
            continue;
        }
        let message = generate_commit_message(ai_commit, repo_root, &diff, log, messages)?;
        log_git_action(
            log,
            GitAiCommitLogKind::Info,
            &format!("repo={} {} {}", repo_root.display(), GIT_AI_COMMIT_COMMAND_LABEL, message),
        );
        let commit_hash = commit_repository(repo_root, &message)?;
        log_git_action(
            log,
            GitAiCommitLogKind::Info,
            &format!(
                "committed {} {}{} message={}",
                repo_root.display(),
                GIT_AI_COMMIT_HASH_LABEL,
                commit_hash,
                message,
            ),
        );
        commit_messages.push(message);
    }
    Ok(GitCommitAllResult { commit_messages })
}

pub fn undo_last_commit_for_repositories(
    repo_roots: &BTreeSet<PathBuf>,
    mode: GitUndoLastCommitMode,
    log: Option<&dyn Fn(GitAiCommitLogKind, &str)>,
    messages: GitAutomationMessages<'_>,
) -> io::Result<GitRepositoryListResult> {
    let mut repositories = Vec::new();
    for repo_root in repo_roots {
        let current_head = read_git_revision(repo_root, &GIT_HEAD_REV_ARGS, messages.no_commits_error)?;
        let commit_count = git_commit_count(repo_root, messages.no_commits_error)?;
        if commit_count < 2 {
            return Err(io::Error::other(format!(
                "{}: {}",
                messages.undo_initial_commit_error,
                repo_root.display(),
            )));
        }
        let args = match mode {
            GitUndoLastCommitMode::Soft => ["reset", "--soft", "HEAD~1"],
            GitUndoLastCommitMode::Mixed => ["reset", "--mixed", "HEAD~1"],
            GitUndoLastCommitMode::Hard => ["reset", "--hard", "HEAD~1"],
        };
        run_and_log_git_command_result(repo_root, &args, log)?;
        let new_head = read_git_revision(repo_root, &GIT_HEAD_REV_ARGS, messages.no_commits_error)?;
        log_git_action(
            log,
            GitAiCommitLogKind::Info,
            &format!(
                "repo={} HEAD {} -> {}",
                repo_root.display(),
                current_head,
                new_head,
            ),
        );
        repositories.push(repo_root.clone());
    }
    Ok(GitRepositoryListResult { repositories })
}

pub fn revert_repositories_to_last_commit(
    repo_roots: &BTreeSet<PathBuf>,
    log: Option<&dyn Fn(GitAiCommitLogKind, &str)>,
    messages: GitAutomationMessages<'_>,
) -> io::Result<GitRepositoryListResult> {
    let mut repositories = Vec::new();
    for repo_root in repo_roots {
        let head = read_git_revision(repo_root, &GIT_HEAD_REV_ARGS, messages.no_commits_error)?;
        run_and_log_git_command_result(repo_root, &["reset", "--hard", "HEAD"], log)?;
        run_and_log_git_command_result(repo_root, &["clean", "-fd"], log)?;
        log_git_action(
            log,
            GitAiCommitLogKind::Info,
            &format!("repo={} restored to {}", repo_root.display(), head),
        );
        repositories.push(repo_root.clone());
    }
    Ok(GitRepositoryListResult { repositories })
}

pub fn fetch_and_merge_main_or_master_for_repositories(
    repo_roots: &BTreeSet<PathBuf>,
    log: Option<&dyn Fn(GitAiCommitLogKind, &str)>,
    messages: GitAutomationMessages<'_>,
) -> io::Result<GitFetchMergeResult> {
    let mut merged_targets = Vec::new();
    for repo_root in repo_roots {
        let remote = resolve_git_remote(repo_root, messages.no_remote_error)?;
        let current_branch = run_git_command_result(repo_root, &GIT_BRANCH_SHOW_CURRENT_ARGS)
            .unwrap_or_default()
            .trim()
            .to_string();
        log_git_action(
            log,
            GitAiCommitLogKind::Info,
            &format!(
                "repo={} remote={} current_branch={}",
                repo_root.display(),
                remote,
                current_branch,
            ),
        );

        let mut merged_branch = None;
        for branch in [GIT_MAIN_BRANCH, GIT_MASTER_BRANCH] {
            let fetch_args = ["fetch", remote.as_str(), branch];
            match run_and_log_git_command_result(repo_root, &fetch_args, log) {
                Ok(_) => {
                    let fetch_head = read_git_revision(
                        repo_root,
                        &GIT_FETCH_HEAD_REV_ARGS,
                        messages.main_or_master_missing_error,
                    )?;
                    log_git_action(
                        log,
                        GitAiCommitLogKind::Info,
                        &format!("repo={} FETCH_HEAD={}", repo_root.display(), fetch_head),
                    );
                    run_and_log_git_command_result(repo_root, &["merge", "--no-edit", "FETCH_HEAD"], log)?;
                    log_git_action(
                        log,
                        GitAiCommitLogKind::Info,
                        &format!(
                            "repo={} merged {}/{} into {}",
                            repo_root.display(),
                            remote,
                            branch,
                            if current_branch.is_empty() {
                                "current branch"
                            } else {
                                current_branch.as_str()
                            },
                        ),
                    );
                    merged_targets.push(format!("{}/{}", remote, branch));
                    merged_branch = Some(branch);
                    break;
                }
                Err(error) if is_missing_remote_branch_error(&error.to_string(), branch) => continue,
                Err(error) => return Err(error),
            }
        }

        if merged_branch.is_none() {
            return Err(io::Error::other(format!(
                "{}: {}",
                messages.main_or_master_missing_error,
                repo_root.display(),
            )));
        }
    }
    Ok(GitFetchMergeResult { merged_targets })
}

fn log_git_action(
    log: Option<&dyn Fn(GitAiCommitLogKind, &str)>,
    kind: GitAiCommitLogKind,
    message: &str,
) {
    if let Some(log) = log {
        log(kind, message);
    }
}

fn log_git_action_multiline(
    log: Option<&dyn Fn(GitAiCommitLogKind, &str)>,
    kind: GitAiCommitLogKind,
    message: &str,
) {
    let mut saw_line = false;
    for line in message.lines() {
        saw_line = true;
        log_git_action(log, kind, line);
    }
    if !saw_line {
        log_git_action(log, kind, "");
    }
}

fn format_git_command(args: &[&str]) -> String {
    format!("git {}", args.join(" "))
}

fn run_git_command_result(cwd: &Path, args: &[&str]) -> io::Result<String> {
    let output = Command::new(GIT_BINARY_NAME)
        .current_dir(cwd)
        .args(args)
        .output()
        .map_err(|error| io::Error::other(error.to_string()))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).to_string());
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let message = if stderr.is_empty() { stdout } else { stderr };
    Err(io::Error::other(message))
}

fn run_and_log_git_command_result(
    cwd: &Path,
    args: &[&str],
    log: Option<&dyn Fn(GitAiCommitLogKind, &str)>,
) -> io::Result<String> {
    let command = format_git_command(args);
    log_git_action(
        log,
        GitAiCommitLogKind::Info,
        &format!("repo={} {}", cwd.display(), command),
    );
    match run_git_command_result(cwd, args) {
        Ok(output) => {
            if !output.trim().is_empty() {
                log_git_action_multiline(log, GitAiCommitLogKind::Info, output.trim_end());
            }
            Ok(output)
        }
        Err(error) => {
            log_git_action(
                log,
                GitAiCommitLogKind::Error,
                &format!("repo={} {} failed: {}", cwd.display(), command, error),
            );
            Err(error)
        }
    }
}

fn read_git_revision(cwd: &Path, args: &[&str], missing_error: &str) -> io::Result<String> {
    run_git_command_result(cwd, args)
        .map(|revision| revision.trim().to_string())
        .map_err(|_| io::Error::other(format!("{}: {}", missing_error, cwd.display())))
}

fn git_commit_count(repo_root: &Path, no_commits_error: &str) -> io::Result<usize> {
    let count = run_git_command_result(repo_root, &GIT_COMMIT_COUNT_ARGS)
        .map_err(|_| io::Error::other(format!("{}: {}", no_commits_error, repo_root.display())))?;
    count
        .trim()
        .parse::<usize>()
        .map_err(|error| io::Error::other(error.to_string()))
}

fn resolve_git_remote(repo_root: &Path, no_remote_error: &str) -> io::Result<String> {
    let remotes = run_git_command_result(repo_root, &GIT_REMOTE_ARGS)
        .map_err(|_| io::Error::other(format!("{}: {}", no_remote_error, repo_root.display())))?;
    let remote_names = remotes
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(ToString::to_string)
        .collect::<Vec<String>>();
    if remote_names.is_empty() {
        return Err(io::Error::other(format!("{}: {}", no_remote_error, repo_root.display())));
    }
    Ok(remote_names
        .iter()
        .find(|remote| remote.as_str() == "origin")
        .cloned()
        .unwrap_or_else(|| remote_names[0].clone()))
}

fn is_missing_remote_branch_error(message: &str, branch: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    lower.contains("couldn't find remote ref") && lower.contains(branch)
        || lower.contains("remote branch") && lower.contains(branch) && lower.contains("not found")
}

fn generate_commit_message(
    ai_commit: &GitAiCommitConfig,
    repo_root: &Path,
    diff: &str,
    log: Option<&dyn Fn(GitAiCommitLogKind, &str)>,
    messages: GitAutomationMessages<'_>,
) -> io::Result<String> {
    let endpoint = normalize_generate_url(&ai_commit.endpoint);
    if endpoint.is_empty() || ai_commit.model.trim().is_empty() {
        return Err(io::Error::other(messages.ai_commit_config_error));
    }
    let prompt = format!(
        "{GIT_AI_COMMIT_PROMPT}\n\nRepository: {}\n\n{}",
        repo_root.display(),
        diff,
    );
    let payload_json = serde_json::json!({
        GIT_OLLAMA_MODEL_KEY: ai_commit.model,
        GIT_OLLAMA_PROMPT_KEY: prompt,
        GIT_OLLAMA_THINK_KEY: ai_commit.use_thinking_model,
        GIT_OLLAMA_STREAM_KEY: false,
    });
    let payload = payload_json.to_string();

    log_git_action(log, GitAiCommitLogKind::Request, &format!("POST {}", endpoint));
    log_git_action(log, GitAiCommitLogKind::Request, GIT_AI_REQUEST_HEADERS_LABEL);
    log_git_action(
        log,
        GitAiCommitLogKind::Request,
        &format!("Content-Type: {}", GIT_OLLAMA_CONTENT_TYPE),
    );
    log_git_action(
        log,
        GitAiCommitLogKind::Request,
        &format!(
            "model={} think={} stream=false timeout_secs={} repo={} diff_chars={}",
            ai_commit.model,
            ai_commit.use_thinking_model,
            ai_commit.timeout_secs,
            repo_root.display(),
            diff.len(),
        ),
    );
    log_git_action(log, GitAiCommitLogKind::Request, GIT_AI_REQUEST_PAYLOAD_LABEL);
    log_git_action_multiline(
        log,
        GitAiCommitLogKind::Request,
        &format!("{GIT_OLLAMA_MODEL_KEY}: {}", ai_commit.model),
    );
    log_git_action_multiline(
        log,
        GitAiCommitLogKind::Request,
        &format!("{GIT_OLLAMA_THINK_KEY}: {}", ai_commit.use_thinking_model),
    );
    log_git_action_multiline(
        log,
        GitAiCommitLogKind::Request,
        &format!("{GIT_OLLAMA_STREAM_KEY}: false"),
    );
    log_git_action(log, GitAiCommitLogKind::Request, GIT_AI_REQUEST_PROMPT_LABEL);
    log_git_action_multiline(log, GitAiCommitLogKind::Request, &prompt);

    let response = ureq::post(&endpoint)
        .set("Content-Type", GIT_OLLAMA_CONTENT_TYPE)
        .timeout(Duration::from_secs(ai_commit.timeout_secs))
        .send_string(&payload)
        .map_err(|error| io::Error::other(error.to_string()))?;
    let response_status = response.status();
    let response_status_text = response.status_text().to_string();
    let response_text = response
        .into_string()
        .map_err(|error| io::Error::other(error.to_string()))?;

    log_git_action(
        log,
        GitAiCommitLogKind::Response,
        &format!("HTTP {} {}", response_status, response_status_text),
    );
    log_git_action(log, GitAiCommitLogKind::Response, GIT_AI_RESPONSE_BODY_LABEL);
    log_git_action_multiline(log, GitAiCommitLogKind::Response, &response_text);

    let json: Value = serde_json::from_str(&response_text)
        .map_err(|error| io::Error::other(error.to_string()))?;
    let message = normalize_commit_message(
        &extract_ai_response(&json, messages.ai_commit_empty_message_error)?,
        messages.ai_commit_empty_message_error,
    )?;
    log_git_action(
        log,
        GitAiCommitLogKind::Response,
        &format!("{} {}", GIT_AI_RESPONSE_MESSAGE_LABEL, message),
    );
    Ok(message)
}

fn normalize_generate_url(url: &str) -> String {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    match trimmed.rsplit_once('/') {
        Some((prefix, GIT_OLLAMA_CHAT_SEGMENT)) => format!("{prefix}/{GIT_OLLAMA_GENERATE_SEGMENT}"),
        _ => trimmed.to_string(),
    }
}

fn extract_ai_response(json: &Value, empty_error: &str) -> io::Result<String> {
    json.get(GIT_OLLAMA_RESPONSE_KEY)
        .and_then(Value::as_str)
        .or_else(|| {
            json.get(GIT_OLLAMA_MESSAGE_KEY)
                .and_then(|message| message.get(GIT_OLLAMA_CONTENT_KEY))
                .and_then(Value::as_str)
        })
        .or_else(|| json.get(GIT_OLLAMA_CONTENT_KEY).and_then(Value::as_str))
        .or_else(|| json.get(GIT_OLLAMA_THINKING_KEY).and_then(Value::as_str))
        .or_else(|| json.get(GIT_OLLAMA_REASONING_KEY).and_then(Value::as_str))
        .map(ToString::to_string)
        .ok_or_else(|| io::Error::other(empty_error))
}

fn normalize_commit_message(content: &str, empty_error: &str) -> io::Result<String> {
    let mut message = content
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default()
        .trim_matches(|character| matches!(character, '"' | '\'' | '`'))
        .to_string();
    let lower = message.to_ascii_lowercase();
    if let Some(stripped) = lower.strip_prefix(GIT_AI_COMMIT_PREFIX) {
        let prefix_length = message.len() - stripped.len();
        message = message[prefix_length..].trim().to_string();
    }
    if let Some(stripped) = message.strip_prefix("- ").or_else(|| message.strip_prefix("* ")) {
        message = stripped.trim().to_string();
    }
    if message.is_empty() {
        return Err(io::Error::other(empty_error));
    }
    Ok(message)
}

fn commit_repository(repo_root: &Path, message: &str) -> io::Result<String> {
    let output = Command::new(GIT_BINARY_NAME)
        .current_dir(repo_root)
        .args(["commit", "-m", message])
        .output()
        .map_err(|error| io::Error::other(error.to_string()))?;
    if output.status.success() {
        return run_git_command_result(repo_root, &GIT_HEAD_REV_ARGS)
            .map(|hash| hash.trim().to_string());
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let message = if stderr.is_empty() { stdout } else { stderr };
    Err(io::Error::other(message))
}