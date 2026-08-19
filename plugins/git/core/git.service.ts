import { simpleGit, SimpleGit, StatusResult } from 'simple-git';
import { GitUndoMode } from './git.types.js';

const GIT_DISCARD_UNSTAGED_CLEAN_ARGS = ['clean', '-fd'];
const GIT_DISCARD_UNSTAGED_RESTORE_ARGS = ['restore', '--worktree', '--', '.'];

import { existsSync } from 'node:fs';

export class GitService {
    private git: SimpleGit;

    constructor(cwd: string) {
        const baseDir = existsSync(cwd) ? cwd : process.cwd();
        this.git = simpleGit(baseDir);
    }

    async getStatus(): Promise<StatusResult> {
        return await this.git.status();
    }

    async getBranches() {
        return await this.git.branch();
    }

    async stageFile(filepath: string) {
        await this.git.add(filepath);
    }

    async unstageFile(filepath: string) {
        await this.git.reset(['HEAD', filepath]);
    }

    async stageAll() {
        await this.git.add('.');
    }

    async stageAllTracked() {
        await this.git.add('-u');
    }

    async unstageAll() {
        await this.git.reset(['HEAD']);
    }

    async commit(message: string) {
        await this.git.commit(message);
    }

    async commitAllModified(message: string) {
        await this.git.raw(['commit', '-am', message]);
    }

    async commitAll(message: string) {
        await this.git.add('.');
        await this.git.commit(message);
    }

    async push() {
        await this.git.push();
    }

    async pull() {
        await this.git.pull();
    }

    async fetch() {
        await this.git.fetch();
    }

    async checkout(branch: string) {
        await this.git.checkout(branch);
    }

    async createBranch(branch: string) {
        await this.git.raw(['checkout', '-b', branch]);
    }

    async clone(target: string, directory?: string, recursive: boolean = false) {
        const args = ['clone', ...(recursive ? ['--recursive'] : []), target, ...(directory ? [directory] : [])];
        await this.git.raw(args);
    }

    async undoLastCommit(mode: GitUndoMode) {
        const flag = `--${mode}`;
        await this.git.reset([flag, 'HEAD~1']);
    }

    async discardUncommittedChanges() {
        await this.git.raw(['reset', '--hard', 'HEAD']);
        await this.git.raw(['clean', '-fd']);
    }

    async discardUnstagedChanges() {
        await this.git.raw(GIT_DISCARD_UNSTAGED_RESTORE_ARGS);
        await this.git.raw(GIT_DISCARD_UNSTAGED_CLEAN_ARGS);
    }

    async fetchAndMergeMainOrMaster() {
        await this.git.fetch();
        const remoteBranches = await this.git.branch(['-r']);
        const target = remoteBranches.all.includes('origin/main')
            ? 'origin/main'
            : (remoteBranches.all.includes('origin/master') ? 'origin/master' : '');

        if (!target) {
            throw new Error('No origin/main or origin/master branch available');
        }

        await this.git.raw(['merge', '--ff-only', target]);
    }

    async getDiff(filepath?: string, staged: boolean = false): Promise<string> {
        const args = [...(staged ? ['--cached'] : []), ...(filepath ? [filepath] : [])];
        if (args.length > 0) {
            return await this.git.diff(args);
        }
        return await this.git.diff();
    }

    static formatRemoteSummary(ahead: number, behind: number): string {
        if (ahead === 0 && behind === 0) return '';
        if (ahead > 0 && behind === 0) return ` | ahead ${ahead}`;
        if (ahead === 0 && behind > 0) return ` | behind ${behind}`;
        return ` | ahead ${ahead} behind ${behind}`;
    }
}
