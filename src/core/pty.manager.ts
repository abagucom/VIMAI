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
      const ptyProcess = pty.spawn(this.shell, [], {
        name: 'xterm-color',
        cols: process.stdout.columns || 80,
        rows: process.stdout.rows || 24,
        cwd: cwd,
        env: process.env as any
      });

      const command = startupCommand.trim();
      if (command) {
        const initialCommand = NeovimService.isLaunchCommand(command) ? `exec ${command}` : command;
        ptyProcess.write(`${initialCommand}\r`);
      }

      return ptyProcess;
    } catch (error) {
      console.error('Failed to spawn PTY:', error);
      throw error;
    }
  }
}
