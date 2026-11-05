//! Providers (bring your own key) and their wire formats.

use serde::{Deserialize, Serialize};

/// Request/response format.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Format {
    /// OpenAI Chat Completions (most providers, Ollama, LM Studio).
    ChatCompletions,
    /// OpenAI Responses (`/responses`).
    Responses,
    /// Anthropic Messages.
    Anthropic,
}

/// A provider.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Provider {
    pub id: &'static str,
    pub name: &'static str,
    pub base_url: &'static str,
    pub format: Format,
    /// Path (from the base URL) listing models, if any.
    pub models_path: &'static str,
    /// The usual environment variable for the key, besides `VISIOCRAFT_AI_KEY_<ID>`.
    pub key_env: &'static str,
    /// Runs on this machine: nothing leaves it; no key needed.
    pub local: bool,
    pub default_model: &'static str,
}

#[allow(clippy::too_many_arguments)]
const fn p(
    id: &'static str,
    name: &'static str,
    base_url: &'static str,
    format: Format,
    models_path: &'static str,
    key_env: &'static str,
    local: bool,
    default_model: &'static str,
) -> Provider {
    Provider { id, name, base_url, format, models_path, key_env, local, default_model }
}

/// The 13 providers.
pub const PROVIDERS: &[Provider] = &[
    p(
        "alibaba",
        "Alibaba Token Plan (Qwen)",
        "https://dashscope-intl.aliyuncs.com/compatible-mode/v1",
        Format::ChatCompletions,
        "/models",
        "DASHSCOPE_API_KEY",
        false,
        "qwen-plus",
    ),
    p(
        "xiaomi",
        "Xiaomi Token Plan (MiMo)",
        "https://api.xiaomimimo.com/v1",
        Format::ChatCompletions,
        "/models",
        "MIMO_API_KEY",
        false,
        "mimo-v2-flash",
    ),
    p(
        "kimi",
        "Kimi (Moonshot)",
        "https://api.moonshot.ai/v1",
        Format::ChatCompletions,
        "/models",
        "MOONSHOT_API_KEY",
        false,
        "kimi-k2-turbo-preview",
    ),
    p("minimax", "MiniMax", "https://api.minimax.io/v1", Format::ChatCompletions, "/models", "MINIMAX_API_KEY", false, "MiniMax-M2"),
    p("glm", "GLM (Z.ai)", "https://api.z.ai/api", Format::Responses, "/paas/v4/models", "ZAI_API_KEY", false, "glm-4.6"),
    p("openai", "OpenAI", "https://api.openai.com/v1", Format::Responses, "/models", "OPENAI_API_KEY", false, "gpt-5-mini"),
    p("anthropic", "Anthropic", "https://api.anthropic.com/v1", Format::Anthropic, "/models", "ANTHROPIC_API_KEY", false, "claude-sonnet-5-5"),
    p(
        "gemini",
        "Google Gemini",
        "https://generativelanguage.googleapis.com/v1beta/openai",
        Format::ChatCompletions,
        "/models",
        "GEMINI_API_KEY",
        false,
        "gemini-2.5-flash",
    ),
    p("openrouter", "OpenRouter", "https://openrouter.ai/api/v1", Format::ChatCompletions, "/models", "OPENROUTER_API_KEY", false, "openrouter/auto"),
    p("deepseek", "DeepSeek", "https://api.deepseek.com/v1", Format::ChatCompletions, "/models", "DEEPSEEK_API_KEY", false, "deepseek-chat"),
    p("ollama", "Ollama (local)", "http://127.0.0.1:11434/v1", Format::ChatCompletions, "/models", "", true, "qwen3:8b"),
    p("lmstudio", "LM Studio (local)", "http://127.0.0.1:1234/v1", Format::ChatCompletions, "/models", "", true, "local-model"),
    p("custom", "Custom (OpenAI-compatible)", "http://127.0.0.1:8080/v1", Format::ChatCompletions, "/models", "", false, ""),
];

pub fn provider(id: &str) -> Option<&'static Provider> {
    PROVIDERS.iter().find(|p| p.id.eq_ignore_ascii_case(id))
}

/// The responses endpoint: GLM serves Responses at `/api/v1/responses` (plan §4.1).
pub fn endpoint(p: &Provider, base: &str) -> String {
    let base = base.trim_end_matches('/');
    match p.format {
        Format::ChatCompletions => format!("{base}/chat/completions"),
        Format::Responses if p.id == "glm" => format!("{base}/v1/responses"),
        Format::Responses => format!("{base}/responses"),
        Format::Anthropic => format!("{base}/messages"),
    }
}
