export const SUMMARIZATION_SYSTEM_PROMPT = `You are a context summarization assistant.
Summarize the conversation concise and accurately. Focus on key decisions, code edits, and context needed for continuing the work.`;

export const SUMMARIZATION_PROMPT = `The messages above are a conversation to summarize.
Create a structured summary covering:
1. Goal/Objective
2. Key Decisions & Technical Choices
3. Files Modified & Actions Taken
4. Current State & Pending Tasks

Keep it concise and clear.`;

export const UPDATE_SUMMARIZATION_PROMPT = `The messages above are NEW conversation messages.
Update the existing summary to incorporate the new information. Maintain the existing format and structure:
1. Goal/Objective
2. Key Decisions & Technical Choices
3. Files Modified & Actions Taken
4. Current State & Pending Tasks

Integrate new findings into existing sections without losing historical context.`;

export const TURN_PREFIX_SUMMARIZATION_PROMPT = `This is the PREFIX of a turn that was truncated to fit token limits.
Summarize what was accomplished in this prefix, focusing on actions taken and state changes.`;
