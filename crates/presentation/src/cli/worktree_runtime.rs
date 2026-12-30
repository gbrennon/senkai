use std::path::Path;
use std::process::Command;
use std::rc::Rc;

use senkai_core::error::{Error, Result};
use senkai_core::ports::MultiplexerPort;
use senkai_core::worktree_resolver::WorktreeResolver;

pub struct WorktreeRuntime {
    terminal: Rc<dyn MultiplexerPort>,
}

impl WorktreeRuntime {
    pub fn new(terminal: Rc<dyn MultiplexerPort>) -> Self {
        Self { terminal }
    }

    pub fn open(&self, branch: &str, target: &Path, print_path: bool) -> Result<()> {
        let target = WorktreeResolver.resolve_absolute(target);
        if print_path {
            println!("{target}");
            return Ok(());
        }
        if self.terminal.is_inside_tmux() {
            let command = self.terminal.resolve_shell_command();
            return self
                .terminal
                .select_or_create_window(branch, &target, &command);
        }

        let shell = self.terminal.resolve_shell_command();
        let mut command = Self::interactive_shell_command(&shell, &target);

        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;

            let error = command.exec();
            return Err(Error::new(format!("Failed to start shell: {error}")));
        }

        #[cfg(not(unix))]
        {
            let status = command.status()?;
            if status.success() {
                Ok(())
            } else {
                Err(Error::new(format!("Shell exited with status {status}")))
            }
        }
    }

    fn interactive_shell_command(shell: &str, target: impl AsRef<Path>) -> Command {
        let mut command = Command::new(shell);
        command.arg("-i").current_dir(target);
        command
    }
}

#[cfg(test)]
mod tests {
    use super::WorktreeRuntime;
    #[test]
    fn interactive_shell_command_starts_in_the_selected_worktree() {
        let target = tempfile::tempdir().unwrap();
        let shell = target.path().join("shell");
        std::fs::write(&shell, "#!/bin/sh\npwd\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&shell, std::fs::Permissions::from_mode(0o755)).unwrap();

        let output =
            WorktreeRuntime::interactive_shell_command(&shell.to_string_lossy(), target.path())
                .output()
                .unwrap();

        assert!(output.status.success());
        assert_eq!(
            String::from_utf8_lossy(&output.stdout).trim(),
            target.path().to_string_lossy()
        );
    }
}
