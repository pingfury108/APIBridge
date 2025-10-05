use crate::models::{
    ClaudeContent, ClaudeResponse, ClaudeUsage, OpenAIChoice, OpenAIResponse, OpenAIUsage,
};

/// 将OpenAI格式响应转换为Claude格式
pub fn convert_response(openai_resp: OpenAIResponse) -> ClaudeResponse {
    ClaudeResponse {
        id: format!("msg_{}", &openai_resp.id[8..]), // 简单转换ID格式
        r#type: "message".to_string(),
        role: "assistant".to_string(),
        content: convert_content(&openai_resp.choices),
        model: openai_resp.model, // 模型名称保持原样
        stop_reason: convert_stop_reason(&openai_resp.choices),
        usage: convert_usage(openai_resp.usage),
    }
}

/// 转换响应内容
fn convert_content(choices: &[OpenAIChoice]) -> Vec<ClaudeContent> {
    if let Some(choice) = choices.first() {
        vec![ClaudeContent {
            type_: "text".to_string(),
            text: choice.message.content.clone(),
        }]
    } else {
        vec![]
    }
}

/// 转换停止原因
fn convert_stop_reason(choices: &[OpenAIChoice]) -> String {
    if let Some(choice) = choices.first() {
        match choice.finish_reason.as_deref() {
            Some("stop") => "end_turn".to_string(),
            Some("length") => "max_tokens".to_string(),
            Some(reason) => reason.to_string(),
            None => "end_turn".to_string(),
        }
    } else {
        "end_turn".to_string()
    }
}

/// 转换使用量统计
fn convert_usage(openai_usage: OpenAIUsage) -> ClaudeUsage {
    ClaudeUsage {
        input_tokens: openai_usage.prompt_tokens,
        output_tokens: openai_usage.completion_tokens,
    }
}
