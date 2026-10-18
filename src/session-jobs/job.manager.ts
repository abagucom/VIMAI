import { EventEmitter } from 'events';

export enum JobStatus {
    Pending = 'Pending',
    Running = 'Running',
    Completed = 'Completed',
    Failed = 'Failed',
}

export interface Job {
    id: string;
    pluginId: string;
    label: string;
    status: JobStatus;
    progress?: number;
    error?: string;
    result?: any;
}

export class JobManager extends EventEmitter {
    private jobs: Map<string, Job> = new Map();

    createJob(pluginId: string, label: string): string {
        const id = Math.random().toString(36).substring(7);
        const job: Job = { id, pluginId, label, status: JobStatus.Pending };
        this.jobs.set(id, job);
        this.emit('jobCreated', job);
        return id;
    }

    updateJob(id: string, updates: Partial<Job>) {
        const job = this.jobs.get(id);
        if (job) {
            Object.assign(job, updates);
            this.emit('jobUpdated', job);
        }
    }

    getJob(id: string): Job | undefined {
        return this.jobs.get(id);
    }

    getAllJobs(): Job[] {
        return Array.from(this.jobs.values());
    }
}

