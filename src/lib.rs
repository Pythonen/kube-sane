pub mod graph;
pub mod model;
pub mod parse;
pub mod render;
pub mod rules;

use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::model::Cluster;
use crate::render::helm::HelmRenderOptions;
use crate::rules::{Finding, Severity};

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub enum InputMode {
    #[default]
    Auto,
    Manifests,
    Helm,
}

#[derive(Debug, Clone, Default)]
pub struct CheckOptions {
    pub input_mode: InputMode,
    pub helm: HelmOptions,
    pub references: ReferenceValidationOptions,
}

#[derive(Debug, Clone, Default)]
pub struct HelmOptions {
    pub values_files: Vec<PathBuf>,
    pub set_values: Vec<String>,
    pub namespace: Option<String>,
    pub kube_version: Option<String>,
    pub api_versions: Vec<String>,
    pub dependency_build: bool,
    pub release_name: Option<String>,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub enum MissingRefPolicy {
    #[default]
    Strict,
    Warn,
    Ignore,
}

#[derive(Debug, Clone, Default)]
pub struct ReferenceValidationOptions {
    pub missing_ref_policy: MissingRefPolicy,
    pub allow_missing_secrets: Vec<String>,
    pub allow_missing_config_maps: Vec<String>,
}

#[derive(Debug, Error)]
pub enum KubeSaneError {
    #[error("failed to load manifests: {0}")]
    Load(String),
    #[error("failed to render helm chart: {0}")]
    HelmRender(String),
}

pub fn check_path(path: &Path) -> Result<Vec<Finding>, KubeSaneError> {
    check_path_with_options(path, &CheckOptions::default())
}

pub fn check_path_with_options(
    path: &Path,
    options: &CheckOptions,
) -> Result<Vec<Finding>, KubeSaneError> {
    let cluster = match options.input_mode {
        InputMode::Manifests => {
            parse::load_cluster(path).map_err(|err| KubeSaneError::Load(err.to_string()))?
        }
        InputMode::Helm => {
            let rendered = render::helm::render_chart(path, &to_helm_render_options(&options.helm))
                .map_err(|err| KubeSaneError::HelmRender(err.to_string()))?;
            parse::load_cluster_from_str(&rendered)
                .map_err(|err| KubeSaneError::Load(err.to_string()))?
        }
        InputMode::Auto => {
            if render::helm::is_chart_path(path) {
                let rendered =
                    render::helm::render_chart(path, &to_helm_render_options(&options.helm))
                        .map_err(|err| KubeSaneError::HelmRender(err.to_string()))?;
                parse::load_cluster_from_str(&rendered)
                    .map_err(|err| KubeSaneError::Load(err.to_string()))?
            } else {
                parse::load_cluster(path).map_err(|err| KubeSaneError::Load(err.to_string()))?
            }
        }
    };

    Ok(check_cluster_with_reference_options(
        &cluster,
        &options.references,
    ))
}

fn to_helm_render_options(options: &HelmOptions) -> HelmRenderOptions {
    HelmRenderOptions {
        values_files: options.values_files.clone(),
        set_values: options.set_values.clone(),
        namespace: options.namespace.clone(),
        kube_version: options.kube_version.clone(),
        api_versions: options.api_versions.clone(),
        dependency_build: options.dependency_build,
        release_name: options.release_name.clone(),
    }
}

pub fn check_cluster(cluster: &Cluster) -> Vec<Finding> {
    check_cluster_with_reference_options(cluster, &ReferenceValidationOptions::default())
}

pub fn check_cluster_with_reference_options(
    cluster: &Cluster,
    options: &ReferenceValidationOptions,
) -> Vec<Finding> {
    let mut findings = Vec::new();

    findings.extend(rules::validate_service_selectors(cluster));
    findings.extend(rules::validate_ingress_backends(cluster));
    findings.extend(rules::validate_service_port_targets(cluster));
    findings.extend(rules::validate_service_account_references(cluster));
    findings.extend(rules::validate_config_map_references(cluster, options));
    findings.extend(rules::validate_secret_references(cluster, options));
    findings.extend(rules::validate_probe_ports(cluster));
    findings.extend(rules::validate_namespaces(cluster));

    findings.sort_by(|a, b| {
        a.severity
            .cmp(&b.severity)
            .then_with(|| a.code.cmp(b.code))
            .then_with(|| a.message.cmp(&b.message))
    });
    findings
}

pub fn has_errors(findings: &[Finding]) -> bool {
    findings
        .iter()
        .any(|finding| finding.severity == Severity::Error)
}

#[cfg(test)]
mod tests {
    use crate::parse;

    use super::check_cluster;
    use super::{
        MissingRefPolicy, ReferenceValidationOptions, check_cluster_with_reference_options,
    };

    #[test]
    fn flags_service_without_matching_workload() {
        let yaml = r#"
apiVersion: v1
kind: Service
metadata:
  name: api
  namespace: demo
spec:
  selector:
    app: api
  ports:
    - port: 80
---
apiVersion: apps/v1
kind: Deployment
metadata:
  name: api
  namespace: demo
spec:
  template:
    metadata:
      labels:
        app: worker
    spec:
      containers:
        - name: app
          image: nginx
          ports:
            - containerPort: 3000
"#;

        let cluster = parse::load_cluster_from_str(yaml).expect("cluster should parse");
        let findings = check_cluster(&cluster);

        assert!(
            findings
                .iter()
                .any(|finding| finding.code == "SVC_SELECTOR_NO_MATCH")
        );
    }

    #[test]
    fn flags_ingress_with_missing_service() {
        let yaml = r#"
apiVersion: networking.k8s.io/v1
kind: Ingress
metadata:
  name: web
  namespace: demo
spec:
  rules:
    - http:
        paths:
          - path: /
            pathType: Prefix
            backend:
              service:
                name: api
                port:
                  number: 80
"#;

        let cluster = parse::load_cluster_from_str(yaml).expect("cluster should parse");
        let findings = check_cluster(&cluster);

        assert!(
            findings
                .iter()
                .any(|finding| finding.code == "INGRESS_BACKEND_MISSING_SERVICE")
        );
    }

    #[test]
    fn flags_service_target_port_mismatch() {
        let yaml = r#"
apiVersion: apps/v1
kind: Deployment
metadata:
  name: api
  namespace: demo
spec:
  template:
    metadata:
      labels:
        app: api
    spec:
      containers:
        - name: app
          image: nginx
          ports:
            - containerPort: 3000
---
apiVersion: v1
kind: Service
metadata:
  name: api
  namespace: demo
spec:
  selector:
    app: api
  ports:
    - port: 80
      targetPort: 80
"#;

        let cluster = parse::load_cluster_from_str(yaml).expect("cluster should parse");
        let findings = check_cluster(&cluster);

        assert!(
            findings
                .iter()
                .any(|finding| finding.code == "SVC_TARGET_PORT_UNMATCHED")
        );
    }

    #[test]
    fn supports_ingress_service_named_port() {
        let yaml = r#"
apiVersion: v1
kind: Service
metadata:
  name: api
  namespace: demo
spec:
  selector:
    app: api
  ports:
    - name: http
      port: 80
---
apiVersion: networking.k8s.io/v1
kind: Ingress
metadata:
  name: web
  namespace: demo
spec:
  rules:
    - http:
        paths:
          - path: /
            pathType: Prefix
            backend:
              service:
                name: api
                port:
                  name: http
"#;

        let cluster = parse::load_cluster_from_str(yaml).expect("cluster should parse");
        let findings = check_cluster(&cluster);

        assert!(
            !findings
                .iter()
                .any(|finding| finding.code == "INGRESS_BACKEND_PORT_MISSING")
        );
    }

    #[test]
    fn flags_unknown_declared_namespace_references() {
        let yaml = r#"
apiVersion: v1
kind: Namespace
metadata:
  name: demo
---
apiVersion: v1
kind: Service
metadata:
  name: api
  namespace: ghost
spec:
  selector:
    app: api
  ports:
    - port: 80
"#;

        let cluster = parse::load_cluster_from_str(yaml).expect("cluster should parse");
        let findings = check_cluster(&cluster);

        assert!(
            findings
                .iter()
                .any(|finding| finding.code == "NAMESPACE_NOT_FOUND")
        );
    }

    #[test]
    fn flags_missing_configmap_and_secret_references() {
        let yaml = r#"
apiVersion: apps/v1
kind: Deployment
metadata:
  name: api
  namespace: demo
spec:
  template:
    metadata:
      labels:
        app: api
    spec:
      containers:
        - name: app
          image: nginx
          env:
            - name: CONFIG_VALUE
              valueFrom:
                configMapKeyRef:
                  name: app-config
                  key: value
            - name: SECRET_VALUE
              valueFrom:
                secretKeyRef:
                  name: app-secret
                  key: value
"#;

        let cluster = parse::load_cluster_from_str(yaml).expect("cluster should parse");
        let findings = check_cluster(&cluster);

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
    fn flags_probe_port_mismatch() {
        let yaml = r#"
apiVersion: apps/v1
kind: Deployment
metadata:
  name: api
  namespace: demo
spec:
  template:
    metadata:
      labels:
        app: api
    spec:
      containers:
        - name: app
          image: nginx
          ports:
            - containerPort: 3000
          livenessProbe:
            httpGet:
              path: /health
              port: 8080
"#;

        let cluster = parse::load_cluster_from_str(yaml).expect("cluster should parse");
        let findings = check_cluster(&cluster);

        assert!(
            findings
                .iter()
                .any(|finding| finding.code == "WORKLOAD_PROBE_PORT_UNMATCHED")
        );
    }

    #[test]
    fn warns_for_missing_secret_when_policy_warn() {
        let yaml = r#"
apiVersion: apps/v1
kind: Deployment
metadata:
  name: api
  namespace: demo
spec:
  template:
    metadata:
      labels:
        app: api
    spec:
      containers:
        - name: app
          image: nginx
          env:
            - name: SECRET_VALUE
              valueFrom:
                secretKeyRef:
                  name: app-secret
                  key: value
"#;

        let cluster = parse::load_cluster_from_str(yaml).expect("cluster should parse");
        let options = ReferenceValidationOptions {
            missing_ref_policy: MissingRefPolicy::Warn,
            ..ReferenceValidationOptions::default()
        };
        let findings = check_cluster_with_reference_options(&cluster, &options);

        assert!(
            findings
                .iter()
                .any(|finding| finding.code == "WORKLOAD_SECRET_MISSING")
        );
        assert!(
            findings
                .iter()
                .any(|finding| finding.severity == crate::rules::Severity::Warning)
        );
    }

    #[test]
    fn ignores_allowlisted_missing_secret() {
        let yaml = r#"
apiVersion: apps/v1
kind: Deployment
metadata:
  name: api
  namespace: demo
spec:
  template:
    metadata:
      labels:
        app: api
    spec:
      containers:
        - name: app
          image: nginx
          env:
            - name: SECRET_VALUE
              valueFrom:
                secretKeyRef:
                  name: app-secret
                  key: value
"#;

        let cluster = parse::load_cluster_from_str(yaml).expect("cluster should parse");
        let options = ReferenceValidationOptions {
            allow_missing_secrets: vec!["app-secret".to_string()],
            ..ReferenceValidationOptions::default()
        };
        let findings = check_cluster_with_reference_options(&cluster, &options);

        assert!(
            !findings
                .iter()
                .any(|finding| finding.code == "WORKLOAD_SECRET_MISSING")
        );
    }
}
