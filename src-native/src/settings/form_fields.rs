pub use crate::form_controls::{field, footer, inline_field};

pub const API_OPTIONS: [(&str, &str); 4] = [
    ("openai-completions", "OpenAI Completions"),
    ("anthropic-messages", "Anthropic Messages"),
    ("openai-responses", "OpenAI Responses"),
    ("google-generative-ai", "Google Gemini"),
];
