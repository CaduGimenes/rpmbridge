//! Installs the udev rule that makes the RPM LEDs writable without root.
//!
//! AppImages can't install system files, so the app offers to do it through `pkexec`
//! (polkit shows the system password prompt). The rule is passed on stdin, never through a
//! temporary file another process could swap.

use std::io::{self, Write};
use std::process::{Command, Stdio};

use crate::problem::Problem;

/// The rule shipped in `packaging/`, embedded so the app can install it on its own.
pub const RULE: &str = include_str!("../../../packaging/99-rpmbridge-leds.rules");
pub const RULE_PATH: &str = "/etc/udev/rules.d/99-rpmbridge-leds.rules";

/// Runs as root: saves the rule, reloads udev and re-applies it to LEDs that already exist.
const INSTALL_SCRIPT: &str = "umask 022 && cat > \"$1\" && udevadm control --reload && \
     udevadm trigger --subsystem-match=leds --action=add";

/// `pkexec` exit codes when the user closes the prompt or isn't authorized.
const PKEXEC_DISMISSED: i32 = 126;
const PKEXEC_NOT_AUTHORIZED: i32 = 127;

/// Asks for the admin password and installs the rule. Blocks until the prompt is answered.
pub fn install_rule() -> Result<(), Problem> {
    let mut child = Command::new("pkexec")
        .args(["/bin/sh", "-c", INSTALL_SCRIPT, "sh", RULE_PATH])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => Problem::PkexecMissing,
            _ => Problem::UdevInstallFailed(e.to_string()),
        })?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(RULE.as_bytes())
            .map_err(|e| Problem::UdevInstallFailed(e.to_string()))?;
    }
    let output = child
        .wait_with_output()
        .map_err(|e| Problem::UdevInstallFailed(e.to_string()))?;

    match output.status.code() {
        Some(0) => Ok(()),
        Some(PKEXEC_DISMISSED | PKEXEC_NOT_AUTHORIZED) => Err(Problem::UdevInstallCancelled),
        _ => Err(Problem::UdevInstallFailed(
            String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_rule_targets_only_rpm_leds() {
        let rule = RULE
            .lines()
            .find(|l| !l.trim().is_empty() && !l.starts_with('#'))
            .expect("rule line");
        assert!(rule.contains(r#"SUBSYSTEM=="leds""#));
        assert!(rule.contains(r#"KERNEL=="*::RPM[1-5]""#));
        assert!(rule.contains("/brightness"));
    }
}
