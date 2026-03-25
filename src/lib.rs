pub mod graph;
pub mod model;
pub mod parse;
pub mod rules;

use std::path::Path;

use thiserror::Error;

use crate::model::Cluster;
use crate::rules::{Finding, Severity};

#[derive(Debug, Error)]
pub enum KubeSaneError {
    #[error("failed to load manifests: {0}")]
    Load(String),
}

pub fn check_path(path: &Path) -> Result<Vec<Finding>, KubeSaneError> {
    let cluster = parse::load_cluster(path).map_err(|err| KubeSaneError::Load(err.to_string()))?;
    Ok(check_cluster(&cluster))
}

pub fn check_cluster(cluster: &Cluster) -> Vec<Finding> {
    let mut findings = Vec::new();

    findings.extend(rules::validate_service_selectors(cluster));
    findings.extend(rules::validate_ingress_backends(cluster));
    findings.extend(rules::validate_service_port_targets(cluster));
    findings.extend(rules::validate_service_account_references(cluster));
    findings.extend(rules::validate_config_map_references(cluster));
    findings.extend(rules::validate_secret_references(cluster));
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
}
