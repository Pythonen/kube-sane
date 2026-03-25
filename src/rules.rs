use std::collections::{BTreeMap, BTreeSet};

use crate::MissingRefPolicy;
use crate::ReferenceValidationOptions;
use crate::graph;
use crate::model::{Cluster, ResourceRef, TargetPort};

#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

impl Severity {
    pub fn icon(&self) -> &'static str {
        match self {
            Self::Error => "❌",
            Self::Warning => "⚠️",
            Self::Info => "ℹ️",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
            Self::Info => "info",
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd)]
pub struct Finding {
    pub severity: Severity,
    pub code: &'static str,
    pub message: String,
}

pub fn validate_service_selectors(cluster: &Cluster) -> Vec<Finding> {
    let mut findings = Vec::new();
    let graph = graph::build(cluster);

    for service in &cluster.services {
        if service.selector.is_empty() {
            continue;
        }

        let has_match = graph
            .service_to_workload
            .iter()
            .any(|edge| edge.service == service.reference);

        if !has_match {
            findings.push(Finding {
                severity: Severity::Error,
                code: "SVC_SELECTOR_NO_MATCH",
                message: format!(
                    "Service \"{}\" selects no pods in namespace {}",
                    service.reference.name, service.reference.namespace
                ),
            });
        }
    }

    findings
}

pub fn validate_ingress_backends(cluster: &Cluster) -> Vec<Finding> {
    let mut findings = Vec::new();
    let graph = graph::build(cluster);
    let services: BTreeSet<_> = cluster.services.iter().map(|svc| &svc.reference).collect();

    for edge in graph.ingress_to_service {
        if !services.contains(&&edge.service) {
            findings.push(Finding {
                severity: Severity::Error,
                code: "INGRESS_BACKEND_MISSING_SERVICE",
                message: format!(
                    "Ingress \"{}\" routes to non-existent service \"{}\" in namespace {}",
                    edge.ingress.name, edge.service.name, edge.ingress.namespace
                ),
            });
            continue;
        }

        if let Some(port) = edge.requested_port {
            let target_service = cluster
                .services
                .iter()
                .find(|item| item.reference == edge.service);

            if let Some(service) = target_service {
                let matched = service
                    .ports
                    .iter()
                    .any(|service_port| service_port_matches_ingress(service_port, &port));
                if !matched {
                    findings.push(Finding {
                        severity: Severity::Warning,
                        code: "INGRESS_BACKEND_PORT_MISSING",
                        message: format!(
                            "Ingress \"{}\" targets service \"{}\" port {} that is not exposed",
                            edge.ingress.name,
                            edge.service.name,
                            format_target_port(&port)
                        ),
                    });
                }
            }
        }
    }

    findings
}

pub fn validate_service_port_targets(cluster: &Cluster) -> Vec<Finding> {
    let mut findings = Vec::new();
    let graph = graph::build(cluster);

    let mut workload_ports: BTreeMap<ResourceRef, BTreeSet<TargetPort>> = BTreeMap::new();
    for workload in cluster.workloads() {
        let mut ports = BTreeSet::new();
        for port in &workload.container_ports {
            ports.insert(TargetPort::Number(port.port));
            if let Some(name) = &port.name {
                ports.insert(TargetPort::Name(name.clone()));
            }
        }
        workload_ports.insert(workload.reference.clone(), ports);
    }

    for service in &cluster.services {
        if service.selector.is_empty() || service.ports.is_empty() {
            continue;
        }

        let selected_workloads: Vec<_> = graph
            .service_to_workload
            .iter()
            .filter(|edge| edge.service == service.reference)
            .map(|edge| edge.workload.clone())
            .collect();

        if selected_workloads.is_empty() {
            continue;
        }

        let available_ports = selected_workloads
            .into_iter()
            .filter_map(|workload| workload_ports.get(&workload))
            .fold(BTreeSet::new(), |mut acc, ports| {
                for port in ports {
                    acc.insert(port.clone());
                }
                acc
            });

        for port in &service.ports {
            let expected = port
                .target_port
                .clone()
                .unwrap_or(TargetPort::Number(port.port));
            if !available_ports.contains(&expected) {
                findings.push(Finding {
                    severity: Severity::Warning,
                    code: "SVC_TARGET_PORT_UNMATCHED",
                    message: format!(
                        "Port mismatch in service \"{}\": targetPort={} has no matching container port",
                        service.reference.name,
                        format_target_port(&expected)
                    ),
                });
            }
        }
    }

    findings
}

pub fn validate_service_account_references(cluster: &Cluster) -> Vec<Finding> {
    let mut findings = Vec::new();
    let graph = graph::build(cluster);

    let known_accounts: BTreeSet<_> = cluster
        .service_accounts
        .iter()
        .map(|account| account.reference.clone())
        .collect();

    for edge in graph.workload_to_service_account {
        if !known_accounts.contains(&edge.service_account) {
            findings.push(Finding {
                severity: Severity::Error,
                code: "WORKLOAD_SA_MISSING",
                message: format!(
                    "{} references missing ServiceAccount \"{}\"",
                    edge.workload.display(),
                    edge.service_account.name
                ),
            });
        }
    }

    for edge in graph.rbac_to_service_account {
        if !known_accounts.contains(&edge.service_account) {
            findings.push(Finding {
                severity: Severity::Error,
                code: "RBAC_SA_MISSING",
                message: format!(
                    "{} references missing ServiceAccount \"{}\" in namespace {}",
                    edge.binding.display(),
                    edge.service_account.name,
                    edge.service_account.namespace
                ),
            });
        }
    }

    findings
}

pub fn validate_config_map_references(
    cluster: &Cluster,
    options: &ReferenceValidationOptions,
) -> Vec<Finding> {
    let mut findings = Vec::new();
    let graph = graph::build(cluster);

    let known_config_maps: BTreeSet<_> = cluster
        .config_maps
        .iter()
        .map(|item| item.reference.clone())
        .collect();

    for edge in graph.workload_to_config_map {
        if options
            .allow_missing_config_maps
            .iter()
            .any(|item| item == &edge.config_map.name)
        {
            continue;
        }
        if !known_config_maps.contains(&edge.config_map) {
            let severity = match options.missing_ref_policy {
                MissingRefPolicy::Strict => Severity::Error,
                MissingRefPolicy::Warn => Severity::Warning,
                MissingRefPolicy::Ignore => continue,
            };
            findings.push(Finding {
                severity,
                code: "WORKLOAD_CONFIGMAP_MISSING",
                message: format!(
                    "{} references missing ConfigMap \"{}\"",
                    edge.workload.display(),
                    edge.config_map.name
                ),
            });
        }
    }

    findings
}

pub fn validate_secret_references(
    cluster: &Cluster,
    options: &ReferenceValidationOptions,
) -> Vec<Finding> {
    let mut findings = Vec::new();
    let graph = graph::build(cluster);

    let known_secrets: BTreeSet<_> = cluster
        .secrets
        .iter()
        .map(|item| item.reference.clone())
        .collect();

    for edge in graph.workload_to_secret {
        if options
            .allow_missing_secrets
            .iter()
            .any(|item| item == &edge.secret.name)
        {
            continue;
        }
        if !known_secrets.contains(&edge.secret) {
            let severity = match options.missing_ref_policy {
                MissingRefPolicy::Strict => Severity::Error,
                MissingRefPolicy::Warn => Severity::Warning,
                MissingRefPolicy::Ignore => continue,
            };
            findings.push(Finding {
                severity,
                code: "WORKLOAD_SECRET_MISSING",
                message: format!(
                    "{} references missing Secret \"{}\"",
                    edge.workload.display(),
                    edge.secret.name
                ),
            });
        }
    }

    findings
}

pub fn validate_probe_ports(cluster: &Cluster) -> Vec<Finding> {
    let mut findings = Vec::new();
    let graph = graph::build(cluster);

    let mut ports_by_workload: BTreeMap<ResourceRef, BTreeSet<TargetPort>> = BTreeMap::new();
    for workload in cluster.workloads() {
        let mut ports = BTreeSet::new();
        for container_port in &workload.container_ports {
            ports.insert(TargetPort::Number(container_port.port));
            if let Some(name) = &container_port.name {
                ports.insert(TargetPort::Name(name.clone()));
            }
        }
        ports_by_workload.insert(workload.reference.clone(), ports);
    }

    for edge in graph.workload_probe_ports {
        let Some(available) = ports_by_workload.get(&edge.workload) else {
            continue;
        };
        if !available.contains(&edge.probe_port) {
            findings.push(Finding {
                severity: Severity::Warning,
                code: "WORKLOAD_PROBE_PORT_UNMATCHED",
                message: format!(
                    "{} probe targets port {} that is not exposed by any container",
                    edge.workload.display(),
                    format_target_port(&edge.probe_port)
                ),
            });
        }
    }

    findings
}

pub fn validate_namespaces(cluster: &Cluster) -> Vec<Finding> {
    let mut findings = Vec::new();

    if cluster.namespaces.is_empty() {
        return findings;
    }

    let known_namespaces: BTreeSet<String> = cluster
        .namespaces
        .iter()
        .map(|namespace| namespace.reference.name.clone())
        .collect();

    let mut namespace_references: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for service in &cluster.services {
        push_namespace_reference(&mut namespace_references, &service.reference);
    }
    for ingress in &cluster.ingresses {
        push_namespace_reference(&mut namespace_references, &ingress.reference);
    }
    for deployment in &cluster.deployments {
        push_namespace_reference(&mut namespace_references, &deployment.workload.reference);
    }
    for stateful_set in &cluster.stateful_sets {
        push_namespace_reference(&mut namespace_references, &stateful_set.workload.reference);
    }
    for daemon_set in &cluster.daemon_sets {
        push_namespace_reference(&mut namespace_references, &daemon_set.workload.reference);
    }
    for account in &cluster.service_accounts {
        push_namespace_reference(&mut namespace_references, &account.reference);
    }
    for binding in &cluster.role_bindings {
        push_namespace_reference(&mut namespace_references, &binding.reference);
    }

    for (namespace, resource_list) in namespace_references {
        if namespace.is_empty() || namespace == "default" {
            continue;
        }
        if known_namespaces.contains(&namespace) {
            continue;
        }

        let sample_resource = resource_list
            .first()
            .cloned()
            .unwrap_or_else(|| "resource".to_string());
        findings.push(Finding {
            severity: Severity::Error,
            code: "NAMESPACE_NOT_FOUND",
            message: format!(
                "Namespace \"{}\" is referenced by {} but no Namespace manifest defines it",
                namespace, sample_resource
            ),
        });
    }

    findings
}

fn push_namespace_reference(
    references: &mut BTreeMap<String, Vec<String>>,
    resource: &ResourceRef,
) {
    references
        .entry(resource.namespace.clone())
        .or_default()
        .push(resource.display());
}

fn service_port_matches_ingress(
    service_port: &crate::model::ServicePort,
    ingress_target: &TargetPort,
) -> bool {
    match ingress_target {
        TargetPort::Number(number) => *number == service_port.port,
        TargetPort::Name(name) => service_port.name.as_deref() == Some(name.as_str()),
    }
}

fn format_target_port(port: &TargetPort) -> String {
    match port {
        TargetPort::Number(value) => value.to_string(),
        TargetPort::Name(value) => value.clone(),
    }
}
