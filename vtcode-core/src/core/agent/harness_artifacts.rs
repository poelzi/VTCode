use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

const TASKS_DIR: &str = ".vtcode/tasks";
const CURRENT_TASK_FILE: &str = "current_task.md";
const CURRENT_SPEC_FILE: &str = "current_spec.md";
const CURRENT_CONTRACT_FILE: &str = "current_contract.md";
const CURRENT_EVALUATION_FILE: &str = "current_evaluation.md";
const SUMMARY_PREVIEW_CHARS: usize = 280;

/// Resolve the harness tasks directory.
///
/// When `state_dir` is `Some`, harness state is rooted there instead of
/// below the workspace, so embedding hosts can keep the workspace read-only.
/// When `None`, artifacts stay at `<workspace_root>/.vtcode/tasks` as before.
fn tasks_dir(workspace_root: &Path, state_dir: Option<&Path>) -> PathBuf {
    state_dir.unwrap_or(workspace_root).join(TASKS_DIR)
}

pub fn current_task_path(workspace_root: &Path, state_dir: Option<&Path>) -> PathBuf {
    tasks_dir(workspace_root, state_dir).join(CURRENT_TASK_FILE)
}

pub fn current_spec_path(workspace_root: &Path, state_dir: Option<&Path>) -> PathBuf {
    tasks_dir(workspace_root, state_dir).join(CURRENT_SPEC_FILE)
}

pub fn current_contract_path(workspace_root: &Path, state_dir: Option<&Path>) -> PathBuf {
    tasks_dir(workspace_root, state_dir).join(CURRENT_CONTRACT_FILE)
}

pub fn current_evaluation_path(workspace_root: &Path, state_dir: Option<&Path>) -> PathBuf {
    tasks_dir(workspace_root, state_dir).join(CURRENT_EVALUATION_FILE)
}

pub fn existing_harness_artifact_paths(
    workspace_root: &Path,
    state_dir: Option<&Path>,
) -> Vec<PathBuf> {
    [
        current_spec_path(workspace_root, state_dir),
        current_contract_path(workspace_root, state_dir),
        current_evaluation_path(workspace_root, state_dir),
    ]
    .into_iter()
    .filter(|path| path.exists())
    .collect()
}

pub fn read_spec_summary(workspace_root: &Path, state_dir: Option<&Path>) -> Option<String> {
    read_markdown_summary(&current_spec_path(workspace_root, state_dir), "Spec")
}

pub fn read_contract_summary(workspace_root: &Path, state_dir: Option<&Path>) -> Option<String> {
    read_markdown_summary(
        &current_contract_path(workspace_root, state_dir),
        "Contract",
    )
}

pub fn read_evaluation_summary(workspace_root: &Path, state_dir: Option<&Path>) -> Option<String> {
    read_markdown_summary(
        &current_evaluation_path(workspace_root, state_dir),
        "Evaluation",
    )
}

pub async fn write_spec(
    workspace_root: &Path,
    state_dir: Option<&Path>,
    content: &str,
) -> Result<PathBuf> {
    let path = current_spec_path(workspace_root, state_dir);
    write_artifact(path.as_path(), content, "current spec").await?;
    Ok(path)
}

pub async fn write_evaluation(
    workspace_root: &Path,
    state_dir: Option<&Path>,
    content: &str,
) -> Result<PathBuf> {
    let path = current_evaluation_path(workspace_root, state_dir);
    write_artifact(path.as_path(), content, "current evaluation").await?;
    Ok(path)
}

pub async fn write_contract(
    workspace_root: &Path,
    state_dir: Option<&Path>,
    content: &str,
) -> Result<PathBuf> {
    let path = current_contract_path(workspace_root, state_dir);
    write_artifact(path.as_path(), content, "current contract").await?;
    Ok(path)
}

async fn write_artifact(path: &Path, content: &str, label: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .with_context(|| format!("create {} directory {}", label, parent.display()))?;
    }

    tokio::fs::write(path, content)
        .await
        .with_context(|| format!("write {} {}", label, path.display()))?;
    Ok(())
}

fn read_markdown_summary(path: &Path, label: &str) -> Option<String> {
    let content = fs::read_to_string(path).ok()?;
    let lines = content
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .filter(|line| !line.starts_with('#'))
        .take(4)
        .collect::<Vec<_>>();
    if lines.is_empty() {
        return None;
    }

    let joined = lines.join(" | ");
    Some(format!("{label}: {}", truncate_summary(&joined)))
}

fn truncate_summary(text: &str) -> String {
    vtcode_commons::formatting::truncate_within(text, SUMMARY_PREVIEW_CHARS, "...")
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn writes_and_summarizes_spec_and_evaluation_artifacts() {
        let temp = tempdir().expect("tempdir");

        write_spec(
            temp.path(),
            None,
            "# Spec\n\nBuild a stronger exec harness.\n\nKeep it resumable.\n",
        )
        .await
        .expect("write spec");
        write_contract(
            temp.path(),
            None,
            "# Contract\n\n- Deliver the requested change.\n- Verify with cargo check.\n",
        )
        .await
        .expect("write contract");
        write_evaluation(
            temp.path(),
            None,
            "# Evaluation\n\nVerdict: fail\n\nNeed another revision round.\n",
        )
        .await
        .expect("write evaluation");

        let paths = existing_harness_artifact_paths(temp.path(), None);
        assert_eq!(paths.len(), 3);
        assert_eq!(
            read_spec_summary(temp.path(), None),
            Some("Spec: Build a stronger exec harness. | Keep it resumable.".to_string())
        );
        assert_eq!(
            read_contract_summary(temp.path(), None),
            Some(
                "Contract: - Deliver the requested change. | - Verify with cargo check."
                    .to_string()
            )
        );
        assert_eq!(
            read_evaluation_summary(temp.path(), None),
            Some("Evaluation: Verdict: fail | Need another revision round.".to_string())
        );
    }

    #[test]
    fn default_artifact_paths_stay_under_workspace() {
        let temp = tempdir().expect("tempdir");
        let workspace = temp.path();

        assert_eq!(
            current_task_path(workspace, None),
            workspace.join(".vtcode/tasks/current_task.md")
        );
        assert_eq!(
            current_spec_path(workspace, None),
            workspace.join(".vtcode/tasks/current_spec.md")
        );
        assert_eq!(
            current_contract_path(workspace, None),
            workspace.join(".vtcode/tasks/current_contract.md")
        );
        assert_eq!(
            current_evaluation_path(workspace, None),
            workspace.join(".vtcode/tasks/current_evaluation.md")
        );
        assert!(existing_harness_artifact_paths(workspace, None).is_empty());
    }

    #[tokio::test]
    async fn state_dir_override_writes_artifacts_outside_read_only_workspace() {
        let temp = tempdir().expect("tempdir");
        let workspace = temp.path().join("workspace");
        fs::create_dir_all(&workspace).expect("workspace");
        let state_dir = temp.path().join("state");

        // A read-only workspace fails any write that still targets it.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&workspace, fs::Permissions::from_mode(0o555))
                .expect("make workspace read-only");
        }

        let spec = write_spec(
            &workspace,
            Some(state_dir.as_path()),
            "# Spec\n\nOverride.\n",
        )
        .await
        .expect("write spec");
        let contract = write_contract(&workspace, Some(state_dir.as_path()), "# Contract\n\nOk.\n")
            .await
            .expect("write contract");
        let evaluation = write_evaluation(
            &workspace,
            Some(state_dir.as_path()),
            "# Evaluation\n\nOk.\n",
        )
        .await
        .expect("write evaluation");

        // Restore write permission so the tempdir can be cleaned up.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&workspace, fs::Permissions::from_mode(0o755))
                .expect("restore workspace permissions");
        }

        let tasks_dir = state_dir.join(".vtcode/tasks");
        assert_eq!(spec, tasks_dir.join("current_spec.md"));
        assert_eq!(contract, tasks_dir.join("current_contract.md"));
        assert_eq!(evaluation, tasks_dir.join("current_evaluation.md"));
        assert_eq!(
            existing_harness_artifact_paths(&workspace, Some(state_dir.as_path())),
            vec![
                tasks_dir.join("current_spec.md"),
                tasks_dir.join("current_contract.md"),
                tasks_dir.join("current_evaluation.md"),
            ]
        );
        assert!(read_spec_summary(&workspace, Some(state_dir.as_path())).is_some());
        assert!(!workspace.join(".vtcode").exists());
    }
}
