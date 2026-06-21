use crate::audio_toolkit::save_wav_file;
use anyhow::{Context, Result};
use serde::Deserialize;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const TRANSCRIBE_ENDPOINT: &str = "https://chatgpt.com/backend-api/transcribe";
const ORIGINATOR: &str = "codex_desktop";
const CODEX_DESKTOP_USER_AGENT: &str = "Codex Desktop/26.611.62324";
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Deserialize)]
struct CodexAuthFile {
    tokens: CodexTokens,
}

#[derive(Deserialize)]
struct CodexTokens {
    access_token: String,
    #[serde(default)]
    account_id: Option<String>,
}

#[derive(Deserialize)]
struct TranscribeResponse {
    text: String,
}

pub fn transcribe(audio: &[f32], language: &str) -> Result<String> {
    let auth = read_codex_auth()?;
    let access_token = auth.tokens.access_token.trim().to_string();
    let account_id = auth
        .tokens
        .account_id
        .map(|account_id| account_id.trim().to_string())
        .filter(|account_id| !account_id.is_empty());
    let language = normalize_language(language);
    let wav_path = temp_wav_path()?;

    let result = (|| {
        save_wav_file(&wav_path, audio)?;
        transcribe_with_curl(&wav_path, &access_token, account_id.as_deref(), language.as_deref())
    })();
    let _ = fs::remove_file(&wav_path);
    result
}

fn transcribe_with_curl(
    wav_path: &std::path::Path,
    access_token: &str,
    account_id: Option<&str>,
    language: Option<&str>,
) -> Result<String> {
    let file_form = format!("file=@{};type=audio/wav;filename=handy.wav", wav_path.display());
    let mut command = Command::new("curl.exe");
    command
        .arg("--silent")
        .arg("--show-error")
        .arg("--request")
        .arg("POST")
        .arg(TRANSCRIBE_ENDPOINT)
        .arg("--config")
        .arg("-")
        .arg("--form")
        .arg(file_form)
        .arg("--write-out")
        .arg("\n%{http_code}")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    if let Some(language) = language {
        command.arg("--form").arg(format!("language={language}"));
    }

    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);

    let mut child = command.spawn().context(
        "Failed to launch curl.exe for Codex Dictation. curl.exe is required on Windows.",
    )?;

    {
        let stdin = child
            .stdin
            .as_mut()
            .context("Failed to open curl.exe stdin")?;
        writeln!(stdin, "header = \"Authorization: Bearer {access_token}\"")?;
        writeln!(stdin, "header = \"originator: {ORIGINATOR}\"")?;
        writeln!(stdin, "header = \"User-Agent: {CODEX_DESKTOP_USER_AGENT}\"")?;
        if let Some(account_id) = account_id {
            writeln!(stdin, "header = \"ChatGPT-Account-Id: {account_id}\"")?;
        }
    }

    let output = child
        .wait_with_output()
        .context("Codex Dictation curl request failed")?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    if !output.status.success() {
        anyhow::bail!(
            "Codex Dictation curl request exited with {}: {}",
            output.status,
            truncate_error_body(stderr.trim())
        );
    }

    let (body, status) = stdout
        .rsplit_once('\n')
        .context("Codex Dictation curl response did not include HTTP status")?;

    if status.trim() != "200" {
        anyhow::bail!(
            "Codex Dictation failed with HTTP {}: {}",
            status.trim(),
            truncate_error_body(body)
        );
    }

    let payload: TranscribeResponse =
        serde_json::from_str(body).context("Failed to parse Codex Dictation response")?;
    Ok(payload.text)
}

fn read_codex_auth() -> Result<CodexAuthFile> {
    let path = codex_auth_path()?;
    let auth_json = fs::read_to_string(&path)
        .with_context(|| format!("Failed to read Codex auth file at {}", path.display()))?;
    let auth: CodexAuthFile =
        serde_json::from_str(&auth_json).context("Failed to parse Codex auth file")?;

    if auth.tokens.access_token.trim().is_empty() {
        anyhow::bail!("Codex auth file does not contain tokens.access_token");
    }

    Ok(auth)
}

fn codex_auth_path() -> Result<PathBuf> {
    if let Some(codex_home) = std::env::var_os("CODEX_HOME") {
        return Ok(PathBuf::from(codex_home).join("auth.json"));
    }

    if let Some(user_profile) = std::env::var_os("USERPROFILE") {
        return Ok(PathBuf::from(user_profile).join(".codex").join("auth.json"));
    }

    if let Some(home) = std::env::var_os("HOME") {
        return Ok(PathBuf::from(home).join(".codex").join("auth.json"));
    }

    anyhow::bail!("Unable to locate ~/.codex/auth.json")
}

fn temp_wav_path() -> Result<PathBuf> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .context("System clock is before UNIX_EPOCH")?
        .as_nanos();
    Ok(std::env::temp_dir().join(format!(
        "handy-codex-dictation-{}-{}.wav",
        std::process::id(),
        now
    )))
}

fn normalize_language(language: &str) -> Option<String> {
    match language {
        "auto" | "" => None,
        "zh-Hans" | "zh-Hant" => Some("zh".to_string()),
        other => Some(other.to_string()),
    }
}

fn truncate_error_body(body: &str) -> String {
    const MAX_LEN: usize = 500;
    if body.chars().count() <= MAX_LEN {
        return body.to_string();
    }
    format!("{}...", body.chars().take(MAX_LEN).collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::normalize_language;

    #[test]
    fn normalizes_codex_dictation_languages() {
        assert_eq!(normalize_language("auto"), None);
        assert_eq!(normalize_language("zh-Hans"), Some("zh".to_string()));
        assert_eq!(normalize_language("zh-Hant"), Some("zh".to_string()));
        assert_eq!(normalize_language("ru"), Some("ru".to_string()));
    }
}
