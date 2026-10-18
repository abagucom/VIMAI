import type { Agent } from "../plugins-tool-view/index.js";
import type { TextContent } from "@earendil-works/vimai-ai";
import type { CustomMessage } from "../../packages/agent/src/harness-output-text/messages.js";

export class PromptQueue {
	private _steeringMessages: string[] = [];
	private _followUpMessages: string[] = [];
	private _pendingNextTurnMessages: CustomMessage[] = [];

	get pendingMessageCount(): number {
		return this._steeringMessages.length + this._followUpMessages.length;
	}

	getSteeringMessages(): readonly string[] {
		return this._steeringMessages;
	}

	getFollowUpMessages(): readonly string[] {
		return this._followUpMessages;
	}

	clearQueue(agent: Agent, emitQueueUpdate: () => void): { steering: string[]; followUp: string[] } {
		const steering = [...this._steeringMessages];
		const followUp = [...this._followUpMessages];
		this._steeringMessages = [];
		this._followUpMessages = [];
		agent.clearAllQueues();
		emitQueueUpdate();
		return { steering, followUp };
	}

	queueSteer(agent: Agent, text: string, emitQueueUpdate: () => void): void {
		this._steeringMessages.push(text);
		emitQueueUpdate();
		const content: TextContent[] = [{ type: "text", text }];
		agent.steer({
			role: "user",
			content,
			timestamp: Date.now(),
		});
	}

	queueFollowUp(agent: Agent, text: string, emitQueueUpdate: () => void): void {
		this._followUpMessages.push(text);
		emitQueueUpdate();
		const content: TextContent[] = [{ type: "text", text }];
		agent.followUp({
			role: "user",
			content,
			timestamp: Date.now(),
		});
	}

	pushPendingNextTurnMessage(msg: CustomMessage): void {
		this._pendingNextTurnMessages.push(msg);
	}

	drainPendingNextTurnMessages(): CustomMessage[] {
		const messages = [...this._pendingNextTurnMessages];
		this._pendingNextTurnMessages = [];
		return messages;
	}

	handleUserMessageStart(messageText: string, emitQueueUpdate: () => void): void {
		if (!messageText) return;
		const steeringIndex = this._steeringMessages.indexOf(messageText);
		if (steeringIndex !== -1) {
			this._steeringMessages.splice(steeringIndex, 1);
			emitQueueUpdate();
		} else {
			const followUpIndex = this._followUpMessages.indexOf(messageText);
			if (followUpIndex !== -1) {
				this._followUpMessages.splice(followUpIndex, 1);
				emitQueueUpdate();
			}
		}
	}
}

