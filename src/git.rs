//! Git CLI integration: status, commit + push, pull, init, remote, clone.  Behaviour matches
//! the legacy backend, including SSH key, GPG signing, and token auth handling.

use crate::credentials::{decrypted_credentials, load_credentials};
use crate::settings::{load_settings_or_default, settings_path, Settings};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq, Default)]
pub struct GitStatus {
    pub is_repo: bool,
    pub branch: String,
    pub changed_files: usize,
    pub ahead: usize,
    pub behind: usize,
}

fn git_output_success(workspace: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .current_dir(workspace)
        .args(args)
        .output()
        .map_err(|e| format!("failed to run git: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if out.status.success() {
        Ok(if stdout.is_empty() { stderr } else { stdout })
    } else {
        Err(if stderr.is_empty() { stdout } else { stderr })
    }
}

pub fn git_status(workspace_path: &str) -> Result<GitStatus, String> {
    let root = Path::new(workspace_path);
    let check = Command::new("git")
        .current_dir(root)
        .args(["rev-parse", "--is-inside-work-tree"])
        .output()
        .map_err(|e| e.to_string())?;

    if !check.status.success() || String::from_utf8_lossy(&check.stdout).trim() != "true" {
        return Ok(GitStatus::default());
    }

    let branch_out = Command::new("git")
        .current_dir(root)
        .args(["branch", "--show-current"])
        .output()
        .map_err(|e| e.to_string())?;
    let branch = if branch_out.status.success() {
        String::from_utf8_lossy(&branch_out.stdout)
            .trim()
            .to_string()
    } else {
        String::new()
    };

    let status_out = Command::new("git")
        .current_dir(root)
        .args(["status", "--porcelain"])
        .output()
        .map_err(|e| e.to_string())?;
    let changed_files = if status_out.status.success() {
        String::from_utf8_lossy(&status_out.stdout)
            .lines()
            .filter(|l| !l.is_empty())
            .count()
    } else {
        0
    };

    let ab_out = Command::new("git")
        .current_dir(root)
        .args(["rev-list", "--left-right", "--count", "HEAD...@{upstream}"])
        .output()
        .map_err(|e| e.to_string())?;

    // Legacy behavior: `rev-list` output is "<left> <right>" where left is ahead; the original
    // code assigned left->behind and right->ahead.  Keep the exact wire interpretation to
    // preserve behavior (and test it explicitly).
    let (behind, ahead) = if ab_out.status.success() {
        let s = String::from_utf8_lossy(&ab_out.stdout);
        let mut parts = s.split_whitespace();
        let left = parts
            .next()
            .and_then(|x| x.parse::<usize>().ok())
            .unwrap_or(0);
        let right = parts
            .next()
            .and_then(|x| x.parse::<usize>().ok())
            .unwrap_or(0);
        (left, right)
    } else {
        (0, 0)
    };

    Ok(GitStatus {
        is_repo: true,
        branch,
        changed_files,
        ahead,
        behind,
    })
}

/// Build the environment overrides for git commands from settings and encrypted credentials.
pub fn git_env_for_settings(workspace_path: &str, settings: &Settings) -> Vec<(String, String)> {
    let mut env = Vec::new();
    if let Some(ref ssh_path) = settings.git.ssh_key_path {
        if !ssh_path.is_empty() {
            env.push((
                "GIT_SSH_COMMAND".to_string(),
                format!("ssh -i {} -o IdentitiesOnly=yes", ssh_path),
            ));
        }
    }
    if let Some(ref gpg_path) = settings.git.gpg_key_path {
        if !gpg_path.is_empty() {
            env.push(("GNUPGHOME".to_string(), gpg_path.clone()));
        }
    }
    if let Some(ref method) = settings.git.auth_method {
        if method == "token" {
            let creds = load_credentials(workspace_path);
            if let Some(ref enc_user) = creds.username {
                if let Ok(u) = crate::credentials::decrypt_value(enc_user) {
                    env.push(("GIT_AUTHOR_NAME".to_string(), u));
                }
            }
            if let Some(ref enc_token) = creds.token {
                if let Ok(t) = crate::credentials::decrypt_value(enc_token) {
                    env.push(("GIT_ASKPASS".to_string(), String::new()));
                    env.push(("GIT_TOKEN_FOR_NOTEDESK".to_string(), t));
                }
            }
        }
    }
    env
}

pub fn maybe_inject_token_in_url(url: &str, workspace_path: &str) -> String {
    let (username, token) = decrypted_credentials(workspace_path);
    if let (Some(user), Some(tok)) = (username, token) {
        if url.starts_with("https://") {
            return url.replacen("https://", &format!("https://{}:{}@", user, tok), 1);
        }
    }
    url.to_string()
}

fn settings_for(workspace_path: &str) -> Settings {
    if settings_path(workspace_path).exists() {
        load_settings_or_default(workspace_path)
    } else {
        crate::settings::default_settings()
    }
}

pub fn git_commit_and_push(workspace_path: &str, message: &str) -> Result<String, String> {
    let root = Path::new(workspace_path);
    let settings = settings_for(workspace_path);

    git_output_success(root, &["add", "-A"])?;
    let commit_msg = if message.is_empty() {
        "Update"
    } else {
        message
    };

    let mut commit_cmd = Command::new("git");
    commit_cmd
        .current_dir(root)
        .args(["commit", "-m", commit_msg]);
    if let Some(ref gpg_path) = settings.git.gpg_key_path {
        if !gpg_path.is_empty() {
            commit_cmd.args(["-S"]);
            commit_cmd.env("GNUPGHOME", gpg_path);
        }
    }
    let commit_out = commit_cmd
        .output()
        .map_err(|e| format!("failed to run git commit: {e}"))?;
    let c_out = String::from_utf8_lossy(&commit_out.stdout).into_owned();
    let c_err = String::from_utf8_lossy(&commit_out.stderr).into_owned();
    if !commit_out.status.success() {
        let msg = format!("{}{}", c_out, c_err);
        if !msg.contains("nothing to commit") {
            return Err(msg.trim().to_string());
        }
    }

    let mut push_cmd = Command::new("git");
    push_cmd.current_dir(root).args(["push"]);
    for (k, v) in git_env_for_settings(workspace_path, &settings) {
        push_cmd.env(k, v);
    }
    if settings.git.auth_method.as_deref() == Some("token") {
        let remote_out = Command::new("git")
            .current_dir(root)
            .args(["remote", "get-url", "origin"])
            .output()
            .ok();
        if let Some(ref ro) = remote_out {
            if ro.status.success() {
                let url = String::from_utf8_lossy(&ro.stdout).trim().to_string();
                let auth_url = maybe_inject_token_in_url(&url, workspace_path);
                if auth_url != url {
                    push_cmd.args(["--repo", &auth_url]);
                }
            }
        }
    }
    let push_out = push_cmd
        .output()
        .map_err(|e| format!("failed to run git push: {e}"))?;
    let p_out = String::from_utf8_lossy(&push_out.stdout).into_owned();
    let p_err = String::from_utf8_lossy(&push_out.stderr).into_owned();
    if !push_out.status.success() {
        return Err(format!("{}{}", p_out, p_err).trim().to_string());
    }
    let combined = format!("{}{}{}{}", c_out, c_err, p_out, p_err);
    Ok(combined.trim().to_string())
}

pub fn git_pull(workspace_path: &str) -> Result<String, String> {
    let root = Path::new(workspace_path);
    let settings = settings_for(workspace_path);

    let mut cmd = Command::new("git");
    cmd.current_dir(root).args(["pull"]);
    for (k, v) in git_env_for_settings(workspace_path, &settings) {
        cmd.env(k, v);
    }
    let out = cmd
        .output()
        .map_err(|e| format!("failed to run git pull: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() {
        return Err(format!("{}{}", stdout, stderr).trim().to_string());
    }
    Ok(format!("{}{}", stdout, stderr).trim().to_string())
}

pub fn git_init(workspace_path: &str) -> Result<String, String> {
    let root = Path::new(workspace_path);
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    git_output_success(root, &["init"])
}

pub fn git_set_remote(workspace_path: &str, url: &str) -> Result<String, String> {
    let root = Path::new(workspace_path);
    let check = Command::new("git")
        .current_dir(root)
        .args(["remote", "get-url", "origin"])
        .output()
        .map_err(|e| e.to_string())?;
    if check.status.success() {
        git_output_success(root, &["remote", "set-url", "origin", url])
    } else {
        git_output_success(root, &["remote", "add", "origin", url])
    }
}

pub fn git_clone(url: &str, workspace_path: &str) -> Result<String, String> {
    let dest = Path::new(workspace_path);
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let out = Command::new("git")
        .args(["clone", url, workspace_path])
        .output()
        .map_err(|e| format!("failed to run git clone: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() {
        return Err(format!("{}{}", stdout, stderr).trim().to_string());
    }
    Ok(format!("{}{}", stdout, stderr).trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::tests::TempDir;

    fn git_available() -> bool {
        Command::new("git")
            .arg("--version")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
        let out = Command::new("git")
            .current_dir(dir)
            .args(args)
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        }
    }

    #[test]
    fn status_reports_non_repo() {
        let dir = TempDir::new("git-norepo");
        if !git_available() {
            return;
        }
        let status = git_status(&dir.path_str()).unwrap();
        assert!(!status.is_repo);
        assert_eq!(status.changed_files, 0);
    }

    #[test]
    fn init_commit_remote_and_status() {
        if !git_available() {
            return;
        }
        let dir = TempDir::new("git-flow");
        let root = dir.path_str();
        fs::write(dir.path().join("note.md"), "hello").unwrap();

        git_init(&root).unwrap();
        // Configure a local identity for the commit in this repo.
        git(dir.path(), &["config", "user.name", "Test"]).unwrap();
        git(dir.path(), &["config", "user.email", "test@example.com"]).unwrap();
        let status = git_status(&root).unwrap();
        assert!(status.is_repo);
        assert_eq!(status.changed_files, 1);

        // Set up a local bare remote (outside the workspace so it isn't tracked) and push
        // through the public API.
        let remote_dir = std::env::temp_dir().join(format!(
            "fosspad-git-remote-{}-{}",
            std::process::id(),
            dir.path().file_name().unwrap().to_string_lossy()
        ));
        let _ = fs::remove_dir_all(&remote_dir);
        let bare = Command::new("git")
            .args(["init", "--bare", remote_dir.to_str().unwrap()])
            .output()
            .unwrap();
        assert!(bare.status.success());
        git_set_remote(&root, remote_dir.to_str().unwrap()).unwrap();
        git(
            dir.path(),
            &["config", "--local", "push.autoSetupRemote", "true"],
        )
        .unwrap();

        let out = git_commit_and_push(&root, "Initial note").unwrap();
        assert!(!out.is_empty());
        let status = git_status(&root).unwrap();
        assert_eq!(status.changed_files, 0);
        assert!(!status.branch.is_empty());

        // Clone into another directory with a local fixture clone.
        let clone_dir = std::env::temp_dir().join(format!(
            "fosspad-git-clone-{}-{}",
            std::process::id(),
            dir.path().file_name().unwrap().to_string_lossy()
        ));
        let _ = fs::remove_dir_all(&clone_dir);
        git_clone(remote_dir.to_str().unwrap(), clone_dir.to_str().unwrap()).unwrap();
        assert!(clone_dir.join("note.md").exists());
        let _ = fs::remove_dir_all(&remote_dir);
        let _ = fs::remove_dir_all(&clone_dir);
    }

    #[test]
    fn token_url_injection_uses_decrypted_credentials() {
        let dir = TempDir::new("git-token");
        let root = dir.path_str();
        assert_eq!(
            maybe_inject_token_in_url("https://github.com/a/b.git", &root),
            "https://github.com/a/b.git"
        );
        crate::credentials::save_git_credentials(&root, Some("ada".into()), Some("tok".into()))
            .unwrap();
        assert_eq!(
            maybe_inject_token_in_url("https://github.com/a/b.git", &root),
            "https://ada:tok@github.com/a/b.git"
        );
        assert_eq!(
            maybe_inject_token_in_url("git@github.com:a/b.git", &root),
            "git@github.com:a/b.git"
        );
    }

    #[test]
    fn git_env_includes_ssh_gpg_and_token_settings() {
        let dir = TempDir::new("git-env");
        let root = dir.path_str();
        crate::credentials::save_git_credentials(&root, Some("u".into()), Some("t".into()))
            .unwrap();
        let mut settings = crate::settings::default_settings();
        settings.git.ssh_key_path = Some("/tmp/id".into());
        settings.git.gpg_key_path = Some("/tmp/gpg".into());
        settings.git.auth_method = Some("token".into());
        let env = git_env_for_settings(&root, &settings);
        let get = |k: &str| env.iter().find(|(a, _)| a == k).map(|(_, b)| b.clone());
        assert_eq!(
            get("GIT_SSH_COMMAND").as_deref(),
            Some("ssh -i /tmp/id -o IdentitiesOnly=yes")
        );
        assert_eq!(get("GNUPGHOME").as_deref(), Some("/tmp/gpg"));
        assert_eq!(get("GIT_AUTHOR_NAME").as_deref(), Some("u"));
        assert_eq!(get("GIT_TOKEN_FOR_NOTEDESK").as_deref(), Some("t"));
    }
}
