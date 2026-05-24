import * as pty from 'node-pty';
import { NeovimService } from './neovim.service.js';

/**
 * Handles terminal sessions, replacing the Rust portable-pty logic.
 */
export class PtyManager {
  private shell: string;

  constructor() {
    this.shell = process.env.SHELL || (process.platform === 'win32' ? 'powershell.exe' : 'bash');
  }

  spawn(cwd: string = process.cwd(), startupCommand: string = '') {
    try {
      const command = startupCommand.trim();
      const shellArgs = this.buildShellArgs(command);
      const ptyProcess = pty.spawn(this.shell, shellArgs, {
        name: 'xterm-color',
        cols: process.stdout.columns || 80,
        rows: process.stdout.rows || 24,
        cwd: cwd,
        env: process.env as any
      });

      if (command && shellArgs.length === 0) {
        ptyProcess.write(`${command}\r`);
      }

      // Intercept Neovim's DSR / OSC 11 background queries to prevent startup hang
      ptyProcess.onData((data: string) => {
        if (data.includes('\x1b[5n')) {
          ptyProcess.write('\x1b[0n');
        }
        if (data.includes('\x1b]11;?\x07') || data.includes('\x1b]11;?\x1b\\')) {
          ptyProcess.write('\x1b]11;rgb:0000/0000/0000\x1b\\');
        }
      });

      return ptyProcess;
    } catch (error) {
      console.error('Failed to spawn PTY:', error);
      throw error;
    }
  }

  private buildShellArgs(command: string): string[] {
    if (!command || !NeovimService.isLaunchCommand(command)) {
      return [];
    }

    return process.platform === 'win32'
      ? ['-NoLogo', '-Command', command]
      : ['-lc', command];
  }
}
