import { describe, it, expect, vi, beforeEach } from 'vitest';
import { NeovimService } from '../../../src/core/neovim.service.js';
import * as path from 'path';

describe('NeovimService', () => {
    it('buildLaunchCommand generates env vars', () => {
        const config = { enabled: true, app_name: 'test', base_command: 'nvim' };
        const cmd = NeovimService.buildLaunchCommand('/root', config);
        expect(cmd).toContain('XDG_CONFIG_HOME="/root/.vimai/nvim/config"');
        expect(cmd).toContain('NVIM_APPNAME="test"');
        expect(cmd).toContain('nvim');
    });
});
