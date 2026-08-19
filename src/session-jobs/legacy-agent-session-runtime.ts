import type { SessionManager } from "../session-storage-io/session-manager.js";
import { createEditToolDefinition } from "../plugins-tool-edit/edit.js";
import { createReadToolDefinition } from "../plugins-tool-read/read.js";

export class LegacyAgentSessionRuntime {
	sessionManager: SessionManager;
	session: any;
	services: any;
	cwd: string;

	constructor(sessionManager?: SessionManager) {
		this.sessionManager = sessionManager ?? ({} as any);
		this.cwd = process.cwd();
		const skills: any[] = [];
		const promptTemplates: any[] = [];
		const self = this;
		this.session = {
			get sessionManager() {
				return self.sessionManager;
			},
			get sessionFile() {
				return self.sessionManager?.getSessionFile?.();
			},
			resourceLoader: {
				getSkills: () => ({ skills }),
			},
			promptTemplates,
			setResources: (res: any) => {
				if (res?.skills) {
					skills.length = 0;
					skills.push(...res.skills);
				}
				if (res?.promptTemplates) {
					promptTemplates.length = 0;
					promptTemplates.push(...res.promptTemplates);
				}
			},
			getAllTools: () => [
				{ name: 'read' },
				{ name: 'bash' },
				{ name: 'edit' },
				{ name: 'write' },
				{ name: 'grep' },
				{ name: 'find' },
				{ name: 'ls' },
			],
			getToolDefinition: (name: string) => {
				if (name === 'edit') return createEditToolDefinition(this.cwd);
				if (name === 'read') return createReadToolDefinition(this.cwd);
				return { name, description: name, parameters: {}, execute: async () => ({ content: [{ type: 'text', text: 'ok' }] }) };
			},
			createReplacedSessionContext: () => ({}),
			dispose: () => {},
		};
		this.services = {
			cwd: this.cwd,
			agentDir: this.cwd,
		};
	}

	setResources(resources: any): void {
		this.session.setResources(resources);
	}

	[key: string]: any;
}
