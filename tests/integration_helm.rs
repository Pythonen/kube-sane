use std::path::{Path, PathBuf};
use std::process::Command;

use kube_sane::{CheckOptions, HelmOptions, InputMode, check_path_with_options};

fn fixture_path(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
}

fn helm_available() -> bool {
    Command::new("helm")
        .arg("version")
        .arg("--short")
        .output()
        .is_ok_and(|output| output.status.success())
}

#[test]
fn helm_chart_validates_in_auto_mode() {
    if !helm_available() {
        return;
    }

    let chart = fixture_path("tests/fixtures/helm/basic-chart");
    let findings = check_path_with_options(&chart, &CheckOptions::default())
        .expect("helm chart should render and validate");

    assert!(
        findings.is_empty(),
        "expected no findings, got {findings:?}"
    );
}

#[test]
fn helm_chart_reports_cross_resource_errors() {
    if !helm_available() {
        return;
    }

    let chart = fixture_path("tests/fixtures/helm/basic-chart");
    let options = CheckOptions {
        input_mode: InputMode::Helm,
        helm: HelmOptions {
            set_values: vec!["ingress.serviceName=ghost".to_string()],
            ..HelmOptions::default()
        },
        ..CheckOptions::default()
    };

    let findings =
        check_path_with_options(&chart, &options).expect("helm chart should render and validate");

    assert!(
        findings
            .iter()
            .any(|finding| finding.code == "INGRESS_BACKEND_MISSING_SERVICE")
    );
}
