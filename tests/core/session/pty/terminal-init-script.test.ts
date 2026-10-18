import { describe, expect, it, vi, beforeEach, afterEach } from 'vitest';
import fs from 'fs';
import path from 'path';
import os from 'os';
import {
    ensureInitScript,
    findInitScriptPath,
    loadEnvFile,
    parseInitScriptLines,
    substituteEnvVars,
    isPasswordPrompt,
    isShellPrompt,
    executeTerminalInitScript,
    DEFAULT_INIT_SCRIPT_CONTENT,
} from '../../../../src/app-session/terminal-init-script.js';

describe('terminal-init-script', () => {
    let tmpDir: string;

    beforeEach(() => {
        tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'vimai-init-test-'));
    });

    afterEach(() => {
        try {
            fs.rmSync(tmpDir, { recursive: true, force: true });
        } catch {}
    });

    it('ensureInitScript creates a default init script if one does not exist', () => {
        const scriptPath = ensureInitScript(tmpDir);
        expect(fs.existsSync(scriptPath)).toBe(true);
        expect(fs.readFileSync(scriptPath, 'utf8')).toBe(DEFAULT_INIT_SCRIPT_CONTENT);
    });

    it('ensureInitScript does not overwrite an existing script', () => {
        const customPath = path.join(tmpDir, 'init_script.sh');
        fs.writeFileSync(customPath, 'echo custom\n', 'utf8');

        const scriptPath = ensureInitScript(tmpDir);
        expect(scriptPath).toBe(customPath);
        expect(fs.readFileSync(scriptPath, 'utf8')).toBe('echo custom\n');
    });

    it('findInitScriptPath resolves root or .vimai paths', () => {
        expect(findInitScriptPath(tmpDir)).toBeNull();

        const rootScript = path.join(tmpDir, 'init_script.sh');
        fs.writeFileSync(rootScript, 'echo root\n', 'utf8');
        expect(findInitScriptPath(tmpDir)).toBe(rootScript);

        fs.unlinkSync(rootScript);
        const vimaiDir = path.join(tmpDir, '.vimai');
        fs.mkdirSync(vimaiDir);
        const vimaiScript = path.join(vimaiDir, 'init_script.sh');
        fs.writeFileSync(vimaiScript, 'echo vimai\n', 'utf8');
        expect(findInitScriptPath(tmpDir)).toBe(vimaiScript);
    });

    it('loadEnvFile correctly parses .env files with quotes and export statements', () => {
        const envPath = path.join(tmpDir, '.env');
        fs.writeFileSync(
            envPath,
            `# Comment line
export PRITI_PASSWORD="my_secret_password"
SIMPLE_VAR=hello
QUOTED_SINGLE='single_value'
INLINE_COMMENT=foo # this is a comment
EMPTY_VAL=
`,
            'utf8'
        );

        const env = loadEnvFile(tmpDir);
        expect(env.PRITI_PASSWORD).toBe('my_secret_password');
        expect(env.SIMPLE_VAR).toBe('hello');
        expect(env.QUOTED_SINGLE).toBe('single_value');
        expect(env.INLINE_COMMENT).toBe('foo');
    });

    it('parseInitScriptLines pairs {{PASSWORD}} directives and identifies su users', () => {
        const content = `
# Comment
su - priti
{{PRITI_PASSWORD}}
cd Desktop/llama
ls -ltr
`;
        const steps = parseInitScriptLines(content);
        expect(steps).toEqual([
            { command: 'su - priti', passwordVar: 'PRITI_PASSWORD' },
            { command: 'cd Desktop/llama' },
            { command: 'ls -ltr' },
        ]);
    });

    it('parseInitScriptLines infers passwordVar for su command if no explicit placeholder', () => {
        const content = `su - testuser\nls\n`;
        const steps = parseInitScriptLines(content);
        expect(steps[0].command).toBe('su - testuser');
        expect(steps[0].passwordVar).toBe('TESTUSER_PASSWORD');
    });

    it('substituteEnvVars replaces {{VAR}} placeholders correctly', () => {
        const env = { LLAMA_DIR: 'Desktop/llama', TOKEN: 'xyz123' };
        expect(substituteEnvVars('cd {{LLAMA_DIR}} && auth {{TOKEN}}', env)).toBe('cd Desktop/llama && auth xyz123');
    });

    it('isPasswordPrompt detects standard password prompts', () => {
        expect(isPasswordPrompt('Password: ')).toBe(true);
        expect(isPasswordPrompt('Password:')).toBe(true);
        expect(isPasswordPrompt('[sudo] password for priti: ')).toBe(true);
        expect(isPasswordPrompt('Enter password: ')).toBe(true);
        expect(isPasswordPrompt('normal output')).toBe(false);
    });

    it('isShellPrompt detects standard shell prompts', () => {
        expect(isShellPrompt('user@host:~$ ')).toBe(true);
        expect(isShellPrompt('bash-5.1# ')).toBe(true);
        expect(isShellPrompt('> ')).toBe(true);
        expect(isShellPrompt('compiling...')).toBe(false);
    });

    it('executeTerminalInitScript automates sequential commands and responds to password prompts', async () => {
        vi.useFakeTimers();

        const scriptPath = path.join(tmpDir, 'init_script.sh');
        fs.writeFileSync(scriptPath, 'su - priti\n{{PRITI_PASSWORD}}\ncd Desktop/llama\nls -ltr\n', 'utf8');

        const envPath = path.join(tmpDir, '.env');
        fs.writeFileSync(envPath, 'PRITI_PASSWORD=llama_secret\n', 'utf8');

        let dataListener: ((d: string) => void) | null = null;
        const mockPty = {
            write: vi.fn(),
            onData: vi.fn((fn) => {
                dataListener = fn;
            }),
        };

        executeTerminalInitScript(mockPty, tmpDir);

        // Advance initial delay to trigger step 1
        vi.advanceTimersByTime(250);
        expect(mockPty.write).toHaveBeenCalledWith('su - priti\r');

        // Simulate su asking for password
        dataListener!('Password: ');
        expect(mockPty.write).toHaveBeenCalledWith('llama_secret\r');

        // Simulate login success and shell prompt
        dataListener!('priti@host:~$ ');
        vi.advanceTimersByTime(100);
        expect(mockPty.write).toHaveBeenCalledWith('cd Desktop/llama\r');

        // Simulate prompt after cd
        dataListener!('priti@host:~/Desktop/llama$ ');
        vi.advanceTimersByTime(100);
        expect(mockPty.write).toHaveBeenCalledWith('ls -ltr\r');

        vi.useRealTimers();
    });
});

