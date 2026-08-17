import { describe, it, expect } from 'vitest';
import { JobManager, JobStatus } from '../../../../src/core/system/services/process-io/jobs/job.manager.js';

describe('JobManager', () => {
    it('creates jobs with pending status', () => {
        const manager = new JobManager();
        const jobId = manager.createJob('search', 'index workspace');

        expect(manager.getJob(jobId)).toMatchObject({
            id: jobId,
            pluginId: 'search',
            label: 'index workspace',
            status: JobStatus.Pending,
        });
    });

    it('updates existing jobs in place', () => {
        const manager = new JobManager();
        const jobId = manager.createJob('git', 'push');

        manager.updateJob(jobId, { status: JobStatus.Completed, progress: 1, result: 'ok' });

        expect(manager.getJob(jobId)).toMatchObject({
            status: JobStatus.Completed,
            progress: 1,
            result: 'ok',
        });
    });
});