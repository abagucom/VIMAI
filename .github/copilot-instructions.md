# Copilot instructions

## Overview
1. This is a terminal first application built specifically for containers. All features multiple work using keyboard shortcuts.

## Basic Principles
1. **Autonomy**: Take charge. Choose the best path based on best practices and proceed without asking for options. Only report back when the code is working and the pipeline is green. Try all possible options wherever you stuck on a question and see what works and keep whatever is working. Never ask me for any option. Use all routes possible to see which one is right, which is better, which is faster.
2. **Proper testing**: Always update tests cases to include new features and updated scenarios. Always run npm run lint && npm run test before reporting completion. Test file name should always be same as the src file name with .test suffix. For example, if the src file is app.ts, the test file should be app.test.ts.
3. **Simplicity**: 
   - Keep code compact and simple. No unnecessary fallbacks, if-else blocks, try-catch, defaults, or formatting unless explicitly requested.
   - For one line of code use expressions, ternary operators, and inline returns and avoid methods unless it is being reused.
   - Don't send those data from backend which are not used in frontend.
4. **Proper types**: Always use proper types. Avoid using any, unknown, underscore (_) or other catch-all types. Use specific types and interfaces to ensure type safety and clarity.
5. **Code Style**: 
   - For any new feature create a new method and call that in existing methods, never massively modify existing methods.
   - Always declare a const or literal at top of the file for any string or number that you are using anywhere.
   - Never leave useless methods and variable in code, they eat RAM and so money. Never redeclare same variable e.g. private static reprocessorIntervalMs = REPROCESSOR_INTERVAL_MS; instead directly use original one.
   - Never use while true or infinite loops, there must be a condition in the loop.
   - When file becomes more than 500 lines, split it into multiple files. For example, if you have a file called app.ts which has more than 500 lines, split it into multiple files like appController.ts, appService.ts, appUtils.ts etc.
   - Never write to root level directories like /tmp, /dev/null for intermediate tasks, always use "temp" directory in the project itself.
   - Any plugin implementation must live in the `plugins/` directory only. Do not create plugins under `scripts/` or any other folder.
6. **Shortcuts**:
   - Always hardcode shortcuts in `vimai.toml` and never use dynamic shortcuts. For example, if you have a shortcut for opening a file, it should be hardcoded in `vimai.toml` and not generated dynamically based on some conditions.
   - Add all shortcuts in command palette and documentation. For example, if you have a shortcut for opening a file, it should be added in command palette and documentation with proper description.

## Debugging & Error Handling
1. **Log Everything**: Use logs instead of comments to explain code flow. Log variable values and command outputs extensively.
2. **Root Cause Analysis**: NEVER fix issues by retrying, ignoring errors, or adding defensive code (defaults/conditions) to bypass them.
3. **Investigation Workflow**:
   - On ANY error, immediately add more logs and verification steps BEFORE the failure point.
   - Verify assumptions; never guess.
   - Solve the root cause, not the symptom.
   - Ensure every issue fails the pipeline visibly.
4. **Pipeline Integrity**: Never catch errors without either returning or throwing them. It must be visible.

## Folder Structure Rules

These rules apply to `src/`, `tests/`, `plugins/`, and all `packages/*/src` and `packages/*/test` directories.

1. **`src/` root exception**: `src/` may have unlimited sub-folders but only **1 file** (`index.ts`). Same applies to `tests/`, `plugins/`, and package-level `src/` and `test/` roots.

2. **Non-leaf folders** (any folder that contains sub-folders):
   - Maximum **4 sub-folders**
   - Maximum **1 file** (the barrel `index.ts` re-exporting the sub-dirs)

3. **Leaf folders** (folders with no sub-folders):
   - Maximum **4 files**
   - No sub-folders allowed

4. **Max depth**: 4 folder levels from the workspace root. Files may exist at depth 4 or shallower. Example of a valid path at max depth: `src/core/session/manager/session.ts` (4 folders deep).

5. **Meaningful Naming & Logical Organization**:
   - Folder names MUST NOT use synthetic or numbered suffixes (e.g., `*-core1`, `*-core2`, `*-misc1`, `*-misc2`, `*-misc3`, `*-assets1`, `*-js1`, `*-utils1`, `*-view1`, `*-output1`, etc.).
   - Folder names must be meaningful, descriptive, and logical, reflecting their specific technical domain or feature area (e.g., `session-storage`, `theme-utils`, `prompt-templates`).
   - Files must be grouped logically by domain responsibility, never split artificially or given generic numbers just for folder organization.

6. **Enforcement**: Before committing, run the folder audit to ensure no violations:
   ```bash
   # Check non-leaf folders with > 1 file or > 4 sub-dirs
   # Check leaf folders with > 4 files
   # Check max depth > 4
   # Check numbered/synthetic folder names
   npm run check-structure
   ```

7. **Naming**: When splitting a folder to meet the 4-file rule, prefix files with their sub-folder name to keep names self-documenting. E.g. `session-manager/core/session-manager-class.ts`.