import * as pty from 'node-pty';
import { NeovimService } from '../session-jobs/neovim-service.js';

const DSR_STATUS_QUERY = '\x1b[5n';
const DSR_STATUS_RESPONSE = '\x1b[0n';
const OSC_BACKGROUND_QUERY = '\x1b]11;?';
const OSC_BEL_TERMINATOR = '\x07';
const OSC_ST_TERMINATOR = '\x1b\\';
const OSC_BACKGROUND_RESPONSE_BEL = '\x1b]11;rgb:0000/0000/0000\x07';
const OSC_BACKGROUND_RESPONSE_ST = '\x1b]11;rgb:0000/0000/0000\x1b\\';
const TERMINAL_QUERY_BUFFER_LIMIT = 64;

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
      const cols = process.stdout.columns && process.stdout.columns > 1 ? process.stdout.columns : 80;
      const rows = process.stdout.rows && process.stdout.rows > 1 ? process.stdout.rows : 24;
      const ptyProcess = pty.spawn(this.shell, shellArgs, {
        name: 'xterm-color',
        cols,
        rows,
        cwd: cwd,
        env: process.env as any
      });

      if (command && shellArgs.length === 0) {
        ptyProcess.write(`${command}\r`);
      }

      // Intercept Neovim's DSR / OSC 11 background queries to prevent startup hang
      let terminalQueryBuffer = '';
      ptyProcess.onData((data: string) => {
        terminalQueryBuffer = PtyManager.respondToTerminalQueries(ptyProcess, terminalQueryBuffer + data);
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

  private static respondToTerminalQueries(
    ptyProcess: { write(data: string): void },
    data: string,
  ): string {
    let buffer = data;

    while (buffer.includes(DSR_STATUS_QUERY)) {
      buffer = buffer.replace(DSR_STATUS_QUERY, '');
      ptyProcess.write(DSR_STATUS_RESPONSE);
    }

    while (true) {
      const oscQueryIndex = buffer.indexOf(OSC_BACKGROUND_QUERY);
      if (oscQueryIndex === -1) {
        break;
      }

      const oscSuffix = buffer.slice(oscQueryIndex + OSC_BACKGROUND_QUERY.length);
      const belIndex = oscSuffix.indexOf(OSC_BEL_TERMINATOR);
      const stIndex = oscSuffix.indexOf(OSC_ST_TERMINATOR);

      const usesBelTerminator = belIndex !== -1 && (stIndex === -1 || belIndex < stIndex);
      const terminatorLength = usesBelTerminator
        ? OSC_BEL_TERMINATOR.length
        : stIndex !== -1
          ? OSC_ST_TERMINATOR.length
          : 0;
      const terminatorIndex = usesBelTerminator ? belIndex : stIndex;

      if (terminatorIndex === -1 || terminatorLength === 0) {
        buffer = buffer.slice(oscQueryIndex);
        return buffer.slice(-TERMINAL_QUERY_BUFFER_LIMIT);
      }

      const queryLength = OSC_BACKGROUND_QUERY.length + terminatorIndex + terminatorLength;
      buffer = `${buffer.slice(0, oscQueryIndex)}${buffer.slice(oscQueryIndex + queryLength)}`;
      ptyProcess.write(usesBelTerminator ? OSC_BACKGROUND_RESPONSE_BEL : OSC_BACKGROUND_RESPONSE_ST);
    }

    const trailingEscapeIndex = buffer.lastIndexOf('\x1b');
    if (trailingEscapeIndex === -1) {
      return '';
    }

    return buffer.slice(trailingEscapeIndex).slice(-TERMINAL_QUERY_BUFFER_LIMIT);
  }
}
