use crate::models::{ClaudeMessage, ClaudeRequest, OpenAIMessage, OpenAIRequest};

/// 将Claude格式请求转换为OpenAI格式
pub fn convert_request(claude_req: ClaudeRequest) -> OpenAIRequest {
    OpenAIRequest {
        model: claude_req.model, // 模型名称保持原样
        messages: convert_messages(claude_req.messages),
        max_tokens: claude_req.max_tokens,
        temperature: claude_req.temperature,
        stream: claude_req.stream,
    }
}

/// 转换消息列表
fn convert_messages(claude_messages: Vec<ClaudeMessage>) -> Vec<OpenAIMessage> {
    claude_messages
        .into_iter()
        .map(|msg| OpenAIMessage {
            role: msg.role,
            content: msg.content,
        })
        .collect()
}
