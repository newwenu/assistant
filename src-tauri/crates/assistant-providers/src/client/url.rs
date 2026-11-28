/// OpenAI 兼容端点可能被用户填成完整路径的后缀。
pub const OPENAI_ENDPOINT_SUFFIXES: [&str; 3] = ["/chat/completions", "/responses", "/models"];

/// Anthropic 端点可能被用户填成完整路径的后缀。
pub const ANTHROPIC_ENDPOINT_SUFFIXES: [&str; 2] = ["/messages", "/models"];

/// 把用户填写的 `base_url` 归一成可继续拼接路径的基地址：
/// 去掉首尾空白、末尾斜杠，以及已经写进 `base_url` 的完整端点后缀（可叠加，如 `/v1/responses/models`）。
pub fn resolve_api_base(base_url: &str, endpoint_suffixes: &[&str]) -> String {
    let mut base = base_url.trim().trim_end_matches('/').to_string();
    'strip: loop {
        for suffix in endpoint_suffixes {
            if let Some(stripped) = base.strip_suffix(suffix) {
                base = stripped.trim_end_matches('/').to_string();
                continue 'strip;
            }
        }
        break;
    }
    base
}

#[cfg(all(test, feature = "internal-tests"))]
mod tests {
    use super::*;

    #[test]
    fn openai_base_strips_full_endpoint() {
        assert_eq!(
            resolve_api_base(
                "https://gateway.example.com/v1/responses",
                &OPENAI_ENDPOINT_SUFFIXES
            ),
            "https://gateway.example.com/v1"
        );
        assert_eq!(
            resolve_api_base(
                "https://api.openai.com/v1/chat/completions",
                &OPENAI_ENDPOINT_SUFFIXES
            ),
            "https://api.openai.com/v1"
        );
        assert_eq!(
            resolve_api_base(
                "https://gateway.example.com/v1/responses/models",
                &OPENAI_ENDPOINT_SUFFIXES
            ),
            "https://gateway.example.com/v1"
        );
    }

    #[test]
    fn openai_base_keeps_plain_base() {
        assert_eq!(
            resolve_api_base("https://api.openai.com/v1/", &OPENAI_ENDPOINT_SUFFIXES),
            "https://api.openai.com/v1"
        );
        assert_eq!(
            resolve_api_base(
                "  https://api.groq.com/openai/v1  ",
                &OPENAI_ENDPOINT_SUFFIXES
            ),
            "https://api.groq.com/openai/v1"
        );
    }

    #[test]
    fn anthropic_base_strips_full_endpoint() {
        assert_eq!(
            resolve_api_base(
                "https://gateway.example.com/v1/messages",
                &ANTHROPIC_ENDPOINT_SUFFIXES
            ),
            "https://gateway.example.com/v1"
        );
        assert_eq!(
            resolve_api_base("https://api.anthropic.com/v1", &ANTHROPIC_ENDPOINT_SUFFIXES),
            "https://api.anthropic.com/v1"
        );
    }
}
