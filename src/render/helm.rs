use std::path::{Path, PathBuf};
use std::process::Command;

use thiserror::Error;

#[derive(Debug, Clone, Default)]
pub struct HelmRenderOptions {
    pub values_files: Vec<PathBuf>,
    pub set_values: Vec<String>,
    pub namespace: Option<String>,
    pub kube_version: Option<String>,
    pub api_versions: Vec<String>,
    pub dependency_build: bool,
    pub release_name: Option<String>,
}

#[derive(Debug, Error)]
pub enum HelmRenderError {
    #[error("chart path is not a valid helm chart: {0}")]
    InvalidChartPath(String),
    #[error("failed to execute helm command: {0}")]
    Exec(String),
    #[error("helm command failed: {0}")]
    CommandFailed(String),
}

pub fn is_chart_path(path: &Path) -> bool {
    if path.is_file() {
        return path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name == "Chart.yaml");
    }

    path.join("Chart.yaml").is_file()
}

pub fn render_chart(path: &Path, options: &HelmRenderOptions) -> Result<String, HelmRenderError> {
    let chart_dir = if path.is_file() {
        path.parent().ok_or_else(|| {
            HelmRenderError::InvalidChartPath(format!("{} has no parent directory", path.display()))
        })?
    } else {
        path
    };

    if !chart_dir.join("Chart.yaml").is_file() {
        return Err(HelmRenderError::InvalidChartPath(format!(
            "{} does not contain Chart.yaml",
            chart_dir.display()
        )));
    }

    if options.dependency_build {
        run_dependency_build(chart_dir)?;
    }

    run_template(chart_dir, options)
}

fn run_dependency_build(chart_dir: &Path) -> Result<(), HelmRenderError> {
    let output = Command::new("helm")
        .arg("dependency")
        .arg("build")
        .arg(chart_dir)
        .output()
        .map_err(|err| HelmRenderError::Exec(err.to_string()))?;

    if output.status.success() {
        return Ok(());
    }

    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    Err(HelmRenderError::CommandFailed(format!(
        "helm dependency build failed: {}",
        stderr
    )))
}

fn run_template(chart_dir: &Path, options: &HelmRenderOptions) -> Result<String, HelmRenderError> {
    let release_name = options
        .release_name
        .clone()
        .unwrap_or_else(|| "kube-sane".to_string());

    let mut command = Command::new("helm");
    command
        .arg("template")
        .arg(release_name)
        .arg(chart_dir)
        .arg("--include-crds");

    if let Some(namespace) = &options.namespace {
        command.arg("--namespace").arg(namespace);
    }
    if let Some(kube_version) = &options.kube_version {
        command.arg("--kube-version").arg(kube_version);
    }

    for api_version in &options.api_versions {
        command.arg("--api-versions").arg(api_version);
    }
    for values_file in &options.values_files {
        command.arg("--values").arg(values_file);
    }
    for set_value in &options.set_values {
        command.arg("--set").arg(set_value);
    }

    let output = command
        .output()
        .map_err(|err| HelmRenderError::Exec(err.to_string()))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(HelmRenderError::CommandFailed(format!(
            "helm template failed: {}",
            stderr
        )));
    }

    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}
