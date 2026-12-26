use anyhow::{Context, Result};

/// Copies text to the system clipboard using OS-native mechanisms.
pub fn write(text: &str) -> Result<()> {
    let mut clipboard = arboard::Clipboard::new().context("clipboard unavailable")?;
    clipboard
        .set_text(text.to_string())
        .context("failed to write clipboard")
}
