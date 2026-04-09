import { describe, it, expect } from 'vitest';
import { NeovimService } from '../../src/core/neovim.service.js';

// Mocking some of the logic that was in app.rs
describe('App Sidebar Workflow Logic', () => {

    it('buildNvimPaneOpenCommand escapes vimscript paths', () => {
        const preview = NeovimService.buildPaneOpenCommand("dir/it's.rs", false);
        expect(preview).toBe("\x1b:execute 'hide edit ' . fnameescape('dir/it''s.rs')");

        const drop = NeovimService.buildPaneOpenCommand("dir/it's.rs", true);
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
