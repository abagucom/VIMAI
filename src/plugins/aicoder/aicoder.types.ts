export interface Attachment {
    path: string;
    type: 'file' | 'context';
}

export type AICoderHeaderSection = 'provider' | 'model' | 'view';

export interface AICoderMessage {
    role: 'user' | 'assistant' | 'system';
    content: string;
    thinking?: string;
    pending?: boolean;
    requestId?: string;
}

export interface AICoderOptions {
    temperature: number;
    top_p: number;
    top_k: number;
    num_ctx: number;
    repeat_penalty: number;
}

export interface AICoderState {
    draft: string;
    messages: AICoderMessage[];
    attachments: Attachment[];
}
