export const GIT_SIDEBAR_PLUGIN_ID = 'git';
export const SIDEBAR_NAV_ORDER = 20;

export const GIT_TITLE = 'Git';
export const GIT_NO_REPOSITORY_LINE = 'No git repository detected in the current workspace';
export const GIT_ACTIONS_HEADER = 'Actions';
export const GIT_STAGED_HEADER = 'Staged (Enter unstages)';
export const GIT_UNSTAGED_HEADER = 'Changes (Enter stages)';
export const GIT_BRANCHES_HEADER = 'Branches (Enter switches)';
export const GIT_DIFF_HEADER = 'Diff Preview';

export const GIT_EMPTY_STAGED = '  No staged changes';
export const GIT_EMPTY_UNSTAGED = '  Working tree clean';
export const GIT_EMPTY_BRANCHES = '  No local branches';
export const GIT_EMPTY_DIFF = '  No diff preview selected';

export const GIT_REFRESH_LABEL = 'refresh status';
export const GIT_FETCH_LABEL = 'fetch';
export const GIT_PULL_LABEL = 'pull --ff-only';
export const GIT_PUSH_LABEL = 'push';
export const GIT_STAGE_ALL_LABEL = 'stage all';
export const GIT_STAGE_ALL_TRACKED_LABEL = 'stage all tracked';
export const GIT_UNSTAGE_ALL_LABEL = 'unstage all';
export const GIT_COMMIT_LABEL = 'commit';
export const GIT_COMMIT_ALL_MODIFIED_LABEL = 'stage & commit (tracked)';
export const GIT_COMMIT_ALL_LABEL = 'add, stage & commit (all)';
export const GIT_STAGE_ALL_AND_COMMIT_LABEL = 'stage all & AI commit';

export const GIT_UNDO_LAST_COMMIT_LABEL = 'undo last commit';
export const GIT_UNDO_LAST_COMMIT_AND_UNSTAGE_ALL_LABEL = 'undo last commit & unstage changes';
export const GIT_UNDO_LAST_COMMIT_HARD_LABEL = 'undo last commit & discard changes';
export const GIT_REVERT_TO_LAST_COMMIT_LABEL = 'discard uncommitted changes';
export const GIT_FETCH_AND_MERGE_MAIN_OR_MASTER_LABEL = 'fetch & merge main/master';

export const GIT_NEW_BRANCH_LABEL = 'new branch';
export const GIT_SEARCH_BRANCHES_LABEL = 'search branches';
export const GIT_CLONE_LABEL = 'clone';
export const GIT_CLONE_RECURSIVE_LABEL = 'clone --recursive';

export const GIT_SELECTED_MARKER = '>';
export const GIT_UNSELECTED_MARKER = ' ';

export const GIT_BRANCH_SEARCH_PROMPT = 'branch search>';
export const GIT_PULL_COMMAND = 'git pull --ff-only';
export const GIT_FETCH_AND_MERGE_COMMAND = "git fetch && ((git show-ref --verify --quiet refs/heads/main && git merge main) || (git show-ref --verify --quiet refs/heads/master && git merge master))";
export const GIT_COMMIT_PROMPT_COMMAND = "printf 'commit message> '; IFS= read -r message && [ -n \"$message\" ] && git commit -m \"$message\"";
export const GIT_COMMIT_ALL_MODIFIED_PROMPT_COMMAND = "printf 'commit message> '; IFS= read -r message && [ -n \"$message\" ] && git commit -am \"$message\"";
export const GIT_COMMIT_ALL_PROMPT_COMMAND = "printf 'commit message> '; IFS= read -r message && [ -n \"$message\" ] && git add -A && git commit -m \"$message\"";
export const GIT_NEW_BRANCH_PROMPT_COMMAND = "printf 'new branch> '; IFS= read -r branch && [ -n \"$branch\" ] && git checkout -b \"$branch\"";
export const GIT_CLONE_PROMPT_COMMAND = "printf 'repository> '; IFS= read -r repo && [ -n \"$repo\" ] && { printf 'target dir (optional)> '; IFS= read -r dir; if [ -n \"$dir\" ]; then git clone \"$repo\" \"$dir\"; else git clone \"$repo\"; fi; }";
export const GIT_CLONE_RECURSIVE_PROMPT_COMMAND = "printf 'repository> '; IFS= read -r repo && [ -n \"$repo\" ] && git clone --recursive \"$repo\"";

export const pluginId = GIT_SIDEBAR_PLUGIN_ID;
export const pluginOrder = 40;
