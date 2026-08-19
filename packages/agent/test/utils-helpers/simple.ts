import { homedir } from "node:os";
import { join } from "node:path";
import { getModel } from "@earendil-works/vimai-ai";
import { NodeExecutionEnv } from "../../src/harness-env/env-nodejs.ts";
import { InMemorySessionStorage } from "../../src/harness-session-storage/session-memory-storage.ts";
import { Session } from "../../src/harness-session-repo/session.ts";
import { formatSkillsForSystemPrompt } from "../../src/harness-prompts/system-prompt.ts";
import {
	AgentHarness,
	loadSourcedPromptTemplates,
	loadSourcedSkills,
	type PromptTemplate,
	type Skill,
} from "../../src/index.ts";

type Source = { type: "project" | "user" | "path"; dir: string };
type SourcedSkill = Skill & { source: Source };
type SourcedPromptTemplate = PromptTemplate & { source: Source };

const env = new NodeExecutionEnv({ cwd: process.cwd() });

const source = (type: Source["type"], dir: string) => ({ path: dir, source: { type, dir } });
const { skills: sourcedSkills } = await loadSourcedSkills<Source, SourcedSkill>(
	env,
	[
		source("project", join(env.cwd, ".vimai/skills")),
		source("user", join(homedir(), ".vimai/agent/skills")),
		source("path", join(env.cwd, "../../../vimai-skills")),
	],
	(skill, source) => ({ ...skill, source }),
);
const { promptTemplates: sourcedPromptTemplates } = await loadSourcedPromptTemplates<Source, SourcedPromptTemplate>(
	env,
	[source("project", join(env.cwd, ".vimai/prompts")), source("user", join(homedir(), ".vimai/agent/prompts"))],
	(promptTemplate, source) => ({ ...promptTemplate, source }),
);

const session = new Session(new InMemorySessionStorage());
const agent = new AgentHarness({
	env,
	session,
	model: getModel("openai", "gpt-4o")!,
	thinkingLevel: "low",
	systemPrompt: ({ env, resources }: any) =>
		[
			"You are a helpful assistant.",
			formatSkillsForSystemPrompt(resources.skills ?? []),
			`Current working directory: ${env.cwd}`,
		]
			.filter((part) => part.length > 0)
			.join("\n\n"),
	resources: {
		promptTemplates: sourcedPromptTemplates.map(({ promptTemplate }) => promptTemplate),
		skills: sourcedSkills.map(({ skill }) => skill),
	},
});

const response = await agent.prompt("What skills do you have? Any duplicates?");
console.log(response);
