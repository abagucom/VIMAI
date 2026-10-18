import { realpath } from "fs/promises";
import { resolve } from "path";

const fileMutationQueues = new Map<string, Promise<void>>();
let registrationQueue = Promise.resolve();

async function getMutationQueueKey(filePath: string): Promise<string> {
    const resolvedPath = resolve(filePath);
    {
        return await realpath(resolvedPath);
    }
}

/**
 * Serialize file mutation operations targeting the same file.
 * Operations for different files still run in parallel.
 */
export async function withFileMutationQueue<T>(filePath: string, fn: () => Promise<T>): Promise<T> {
    const registration = registrationQueue.then(async () => {
        const key = await getMutationQueueKey(filePath);
        const currentQueue = fileMutationQueues.get(key) ?? Promise.resolve();

        let releaseNext!: () => void;
        const nextQueue = new Promise<void>((resolveQueue) => {
            releaseNext = resolveQueue;
        });
        const chainedQueue = currentQueue.then(() => nextQueue);
        fileMutationQueues.set(key, chainedQueue);

        return { key, currentQueue, chainedQueue, releaseNext };
    });
    
    registrationQueue = registration.then(
        () => undefined,
        () => undefined,
    );

    const { key, currentQueue, chainedQueue, releaseNext } = await registration;
    await currentQueue;
    
    const result = await fn();
    releaseNext();
    if (fileMutationQueues.get(key) === chainedQueue) {
        fileMutationQueues.delete(key);
    }
    return result;
}
