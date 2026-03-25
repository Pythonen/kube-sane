use std::path::Path;

use kube_sane::check_path;

fn fixture_path(relative: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(relative)
        .display()
        .to_string()
}

#[test]
fn valid_fixture_has_no_findings() {
    let path = fixture_path("tests/fixtures/valid/basic-working.yaml");
    let findings = check_path(Path::new(&path)).expect("fixture should parse and validate");
    assert!(
        findings.is_empty(),
        "expected no findings, got {findings:?}"
    );
}

#[test]
fn invalid_fixture_flags_missing_service() {
    let path = fixture_path("tests/fixtures/invalid/missing-service.yaml");
    let findings = check_path(Path::new(&path)).expect("fixture should parse and validate");
    assert!(
        findings
            .iter()
            .any(|finding| finding.code == "INGRESS_BACKEND_MISSING_SERVICE")
    );
}

#[test]
fn invalid_fixture_flags_missing_namespace() {
    let path = fixture_path("tests/fixtures/invalid/namespace-missing.yaml");
    let findings = check_path(Path::new(&path)).expect("fixture should parse and validate");
    assert!(
        findings
            .iter()
            .any(|finding| finding.code == "NAMESPACE_NOT_FOUND")
    );
}

#[test]
fn invalid_fixture_flags_missing_configmap_and_secret() {
    let path = fixture_path("tests/fixtures/invalid/missing-config-secret.yaml");
    let findings = check_path(Path::new(&path)).expect("fixture should parse and validate");
    assert!(
        findings
            .iter()
            .any(|finding| finding.code == "WORKLOAD_CONFIGMAP_MISSING")
    );
    assert!(
        findings
            .iter()
            .any(|finding| finding.code == "WORKLOAD_SECRET_MISSING")
    );
}

#[test]
fn invalid_fixture_flags_probe_port_mismatch() {
    let path = fixture_path("tests/fixtures/invalid/probe-port-mismatch.yaml");
    let findings = check_path(Path::new(&path)).expect("fixture should parse and validate");
    assert!(
        findings
            .iter()
            .any(|finding| finding.code == "WORKLOAD_PROBE_PORT_UNMATCHED")
    );
}

#[test]
fn valid_fixture_accepts_config_secret_and_probe() {
    let path = fixture_path("tests/fixtures/valid/config-secret-and-probe-ok.yaml");
    let findings = check_path(Path::new(&path)).expect("fixture should parse and validate");

    assert!(
        findings
            .iter()
            .all(|finding| finding.code != "WORKLOAD_CONFIGMAP_MISSING")
    );
    assert!(
        findings
            .iter()
            .all(|finding| finding.code != "WORKLOAD_SECRET_MISSING")
    );
    assert!(
        findings
            .iter()
            .all(|finding| finding.code != "WORKLOAD_PROBE_PORT_UNMATCHED")
    );
}
