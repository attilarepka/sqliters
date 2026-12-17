use anyhow::{Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{
    io::{self, Write},
    process::{Command, Stdio},
};

pub fn copy(value: &str) -> Result<()> {
    if copy_with_system_utility(value)? {
        return Ok(());
    }

    let sequence = clipboard_sequence(value);
    let mut stdout = io::stdout().lock();
    stdout
        .write_all(sequence.as_bytes())
        .context("writing clipboard escape sequence")?;
    stdout.flush().context("flushing clipboard escape sequence")
}

fn copy_with_system_utility(value: &str) -> Result<bool> {
    for (program, args) in clipboard_commands() {
        let mut child = match Command::new(program)
            .args(*args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(child) => child,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => {
                return Err(error).with_context(|| format!("starting {program} clipboard command"))
            }
        };

        let mut stdin = child
            .stdin
            .take()
            .context("opening clipboard command input")?;
        stdin
            .write_all(value.as_bytes())
            .context("writing to system clipboard command")?;
        drop(stdin);

        if child
            .wait()
            .with_context(|| format!("waiting for {program} clipboard command"))?
            .success()
        {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(target_os = "linux")]
fn clipboard_commands() -> &'static [(&'static str, &'static [&'static str])] {
    &[
        ("wl-copy", &[]),
        ("xclip", &["-selection", "clipboard"]),
        ("xsel", &["--clipboard", "--input"]),
    ]
}

#[cfg(target_os = "macos")]
fn clipboard_commands() -> &'static [(&'static str, &'static [&'static str])] {
    &[("pbcopy", &[])]
}

#[cfg(target_os = "windows")]
fn clipboard_commands() -> &'static [(&'static str, &'static [&'static str])] {
    &[("clip.exe", &[])]
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
fn clipboard_commands() -> &'static [(&'static str, &'static [&'static str])] {
    &[]
}

fn clipboard_sequence(value: &str) -> String {
    format!("\x1b]52;c;{}\x07", STANDARD.encode(value.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::clipboard_sequence;

    #[test]
    fn clipboard_sequence_encodes_text_for_osc52() {
        assert_eq!(clipboard_sequence("copy me"), "\x1b]52;c;Y29weSBtZQ==\x07");
    }
}
