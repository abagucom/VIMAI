import { pluginLog } from '../plugins-tool-read/plugins.ts';
import { AIService } from '../ai-core/ai-service.js';
import {
	SUMMARIZATION_PROMPT,
	SUMMARIZATION_SYSTEM_PROMPT,
	TURN_PREFIX_SUMMARIZATION_PROMPT,
	UPDATE_SUMMARIZATION_PROMPT,
} from "../ai-core/history-memory-prompts.js";
import {
	estimateTokens,
	prepareCompaction,
} from "../ai-core/history-memory-cutpoint.js";
import {
	getHistorySnapshot,
	getRuntime,
	SUMMARY_EMPTY,
} from "./history.js";

export async function executeCompaction(
    compactionEnabled: boolean,
    reserveTokens: number,
    keepRecentTokens: number,
    maxContextTokens: number,
    endpoint: string,
    model: string,
    force: boolean = false
): Promise<void> {
    const snapshot = getHistorySnapshot();
    const items = snapshot.items;

    let totalTokens = 0;
    for (const item of items) {
        totalTokens += estimateTokens(item.request) + estimateTokens(item.response);
    }
    
    const shouldCompact = force || (compactionEnabled && totalTokens > maxContextTokens - reserveTokens);
    if (!shouldCompact || items.length === 0) {
        if (force) {
            pluginLog('session', 'Compaction forced but history is empty.');
        }
        return;
    }

    const preparation = prepareCompaction(items, keepRecentTokens);
    if (!preparation) {
        return;
    }
    
	let conversationText = "";
	for (const item of preparation.itemsToSummarize) {
		if (item.request) {
			conversationText += "[User]: " + item.request + "\n\n";
		}
		if (item.response) {
			conversationText += "[Assistant]: " + item.response + "\n\n";
		}
	}
	conversationText = conversationText.trim();

	let historyPromptText = "<conversation>\n" + conversationText + "\n</conversation>\n\n";
	if (snapshot.summary && snapshot.summary !== SUMMARY_EMPTY) {
		historyPromptText += "<previous-summary>\n" + snapshot.summary + "\n</previous-summary>\n\n";
		historyPromptText += UPDATE_SUMMARIZATION_PROMPT;
	} else {
		historyPromptText += SUMMARIZATION_PROMPT;
	}

	pluginLog("session", "generating LLM summary for " + preparation.itemsToSummarize.length + " old turns");

	{
		const ollama = new AIService(endpoint);

		let fullHistorySummary = "";
		if (preparation.itemsToSummarize.length > 0 || snapshot.summary) {
			const historyMessages: { role: "system" | "user"; content: string }[] = [
				{ role: "system", content: SUMMARIZATION_SYSTEM_PROMPT },
				{ role: "user", content: historyPromptText },
			];
			{
				const historyStream = ollama.chatStream(model, historyMessages, false);
				for await (const chunk of historyStream) {
					if (chunk.content) {
						fullHistorySummary += chunk.content;
					}
				}
			}
		} else {
			fullHistorySummary = snapshot.summary || "";
		}

		let fullTurnPrefixSummary = "";
		if (preparation.isSplitTurn && preparation.turnPrefixRequest) {
			pluginLog("session", "generating LLM turn prefix summary for split turn");
			const turnPrefixPromptText =
				"<turn-prefix>\n[User]: " +
				preparation.turnPrefixRequest +
				"\n</turn-prefix>\n\n" +
				TURN_PREFIX_SUMMARIZATION_PROMPT;
			const turnPrefixMessages: { role: "system" | "user"; content: string }[] = [
				{ role: "system", content: SUMMARIZATION_SYSTEM_PROMPT },
				{ role: "user", content: turnPrefixPromptText },
			];
			{
				const turnPrefixStream = ollama.chatStream(model, turnPrefixMessages, false);
				for await (const chunk of turnPrefixStream) {
					if (chunk.content) {
						fullTurnPrefixSummary += chunk.content;
					}
				}
			}
		}

		const trimmedHistorySummary = fullHistorySummary.trim();
		const trimmedTurnPrefixSummary = fullTurnPrefixSummary.trim();

		if (trimmedHistorySummary || trimmedTurnPrefixSummary) {
			let finalSummary = trimmedHistorySummary;
			if (trimmedTurnPrefixSummary) {
				finalSummary = trimmedHistorySummary + "\n\n---\n\n**Turn Context (split turn):**\n\n" + trimmedTurnPrefixSummary;
			}

			{
				const runtime = getRuntime();
				const branch = runtime.sessionManager.getBranch();
				const messageEntries = branch.filter((e) => e.type === "message");

				let firstKeptEntryId = "root";
				if (preparation.firstKeptEntryIndex < messageEntries.length) {
					firstKeptEntryId = messageEntries[preparation.firstKeptEntryIndex].id;
				}
				runtime.sessionManager.appendCompaction(finalSummary, firstKeptEntryId, totalTokens);
				pluginLog("session", "recomputed LLM summary, remaining turns mapped.");
			}
		}
	}
}

