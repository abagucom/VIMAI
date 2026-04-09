import { describe, it, expect } from 'vitest';
import * as path from 'path';

// Mocking some of the logic that was in app.rs
describe('App Sidebar Workflow Logic', () => {

    it('buildNvimPaneOpenCommand escapes vimscript paths', () => {
        // Equivalent to build_nvim_pane_open_command in Rust
        const buildCommand = (filePath: string, openEditor: boolean) => {
            const escaped = filePath.replace(/'/g, "''");
            const cmd = openEditor ? 'tab drop ' : 'hide edit ';
            return `\x1b:execute '${cmd}' . fnameescape('${escaped}')`;
        };

        const preview = buildCommand("dir/it's.rs", false);
        expect(preview).toBe("\x1b:execute 'hide edit ' . fnameescape('dir/it''s.rs')");

        const drop = buildCommand("dir/it's.rs", true);
        expect(drop).toBe("\x1b:execute 'tab drop ' . fnameescape('dir/it''s.rs')");
    });

    it('commandMatchesShell pattern checks', () => {
        const commandMatchesShell = (cmd: string, shellPath: string) => {
            return cmd === shellPath || cmd.startsWith(shellPath + ' ');
        };

        expect(commandMatchesShell('/bin/bash', '/bin/bash')).toBe(true);
        expect(commandMatchesShell('/bin/bash -c "ls"', '/bin/bash')).toBe(true);
        expect(commandMatchesShell('nvim file.txt', '/bin/bash')).toBe(false);
    });
});
