export interface Attachment {
    path: string;
    type: 'file' | 'context';
}

export interface AICoderState {
    draft: string;
    messages: any[];
    attachments: Attachment[];
}
