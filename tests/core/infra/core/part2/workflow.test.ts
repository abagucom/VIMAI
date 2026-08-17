import { describe, it, expect } from 'vitest';
import { NeovimService } from '../../../../../src/core/system/services/process-io/neovim/neovim.service.js';

describe('App Sidebar Workflow Logic', () => {

    it('buildNvimPaneOpenCommand escapes vimscript paths', () => {
        const preview = NeovimService.buildPaneOpenCommand("dir/it's.ts", false);
        expect(preview).toBe("\x1b:execute 'hide edit ' . fnameescape('dir/it''s.ts')");

        const drop = NeovimService.buildPaneOpenCommand("dir/it's.ts", true);
        expect(drop).toBe("\x1b:execute 'tab drop ' . fnameescape('dir/it''s.ts')");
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
