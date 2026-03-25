use std::path::PathBuf;

use clap::{Parser, ValueEnum};
use kube_sane::rules::Finding;
use kube_sane::{
    CheckOptions, HelmOptions, InputMode, MissingRefPolicy, ReferenceValidationOptions,
};

#[derive(Debug, Copy, Clone, Eq, PartialEq, ValueEnum)]
enum InputArg {
    Auto,
    Manifests,
    Helm,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, ValueEnum)]
enum MissingRefPolicyArg {
    Strict,
    Warn,
    Ignore,
}

#[derive(Debug, Parser)]
#[command(name = "kube-sane")]
#[command(about = "Cross-resource validator for Kubernetes manifests")]
struct Cli {
    /// Path to a manifest file or a directory
    path: PathBuf,

    /// Input mode
    #[arg(long, value_enum, default_value_t = InputArg::Auto)]
    input: InputArg,

    /// Values files for Helm rendering (repeatable)
    #[arg(long = "values")]
    values_files: Vec<PathBuf>,

    /// Set values for Helm rendering (repeatable)
    #[arg(long = "set")]
    set_values: Vec<String>,

    /// Namespace for Helm rendering
    #[arg(long)]
    namespace: Option<String>,

    /// Kubernetes version for Helm Capabilities
    #[arg(long = "kube-version")]
    kube_version: Option<String>,

    /// API versions for Helm Capabilities.APIVersions (repeatable)
    #[arg(long = "api-version")]
    api_versions: Vec<String>,

    /// Run `helm dependency build` before rendering
    #[arg(long = "helm-dependency-build")]
    helm_dependency_build: bool,

    /// Release name used for `helm template`
    #[arg(long = "helm-release-name")]
    helm_release_name: Option<String>,

    /// Policy for missing Secret/ConfigMap references
    #[arg(long = "missing-ref-policy", value_enum, default_value_t = MissingRefPolicyArg::Strict)]
    missing_ref_policy: MissingRefPolicyArg,

    /// Allow missing Secret by name (repeatable)
    #[arg(long = "allow-missing-secret")]
    allow_missing_secrets: Vec<String>,

    /// Allow missing ConfigMap by name (repeatable)
    #[arg(long = "allow-missing-configmap")]
    allow_missing_config_maps: Vec<String>,
}

fn main() {
    let cli = Cli::parse();
    let options = CheckOptions {
        input_mode: map_input_mode(cli.input),
        helm: HelmOptions {
            values_files: cli.values_files,
            set_values: cli.set_values,
            namespace: cli.namespace,
            kube_version: cli.kube_version,
            api_versions: cli.api_versions,
            dependency_build: cli.helm_dependency_build,
            release_name: cli.helm_release_name,
        },
        references: ReferenceValidationOptions {
            missing_ref_policy: map_missing_ref_policy(cli.missing_ref_policy),
            allow_missing_secrets: cli.allow_missing_secrets,
            allow_missing_config_maps: cli.allow_missing_config_maps,
        },
    };

    match kube_sane::check_path_with_options(&cli.path, &options) {
        Ok(findings) => {
            print_findings(&findings);
            if kube_sane::has_errors(&findings) {
                std::process::exit(1);
            }
        }
        Err(err) => {
            eprintln!("❌ {}", err);
            std::process::exit(2);
        }
    }
}

fn map_input_mode(value: InputArg) -> InputMode {
    match value {
        InputArg::Auto => InputMode::Auto,
        InputArg::Manifests => InputMode::Manifests,
        InputArg::Helm => InputMode::Helm,
    }
}

fn map_missing_ref_policy(value: MissingRefPolicyArg) -> MissingRefPolicy {
    match value {
        MissingRefPolicyArg::Strict => MissingRefPolicy::Strict,
        MissingRefPolicyArg::Warn => MissingRefPolicy::Warn,
        MissingRefPolicyArg::Ignore => MissingRefPolicy::Ignore,
    }
}

fn print_findings(findings: &[Finding]) {
    if findings.is_empty() {
        println!("✅ No cross-resource issues found");
        return;
    }

    for finding in findings {
        println!(
            "{} [{}] {}",
            finding.severity.icon(),
            finding.severity.label(),
            finding.message
        );
    }
}
