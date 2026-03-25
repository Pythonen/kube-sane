use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::Deserialize;
use thiserror::Error;
use walkdir::WalkDir;

use crate::model::{
    Cluster, ClusterRoleBinding, ConfigMap, ContainerPort, DaemonSet, Deployment, Ingress,
    IngressBackend, Namespace, ResourceRef, RoleBinding, Secret, Service, ServiceAccount,
    ServiceAccountSubject, ServicePort, StatefulSet, TargetPort, Workload,
};

#[derive(Debug, Error)]
pub enum ParseError {
    #[error("failed to read path {path}: {source}")]
    Io {
        path: String,
        source: std::io::Error,
    },
    #[error("failed to parse yaml from {path}: {source}")]
    Yaml {
        path: String,
        source: serde_yaml::Error,
    },
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Metadata {
    name: Option<String>,
    namespace: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    api_version: Option<String>,
    kind: Option<String>,
    metadata: Option<Metadata>,
    spec: Option<serde_yaml::Value>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct ServiceSpec {
    selector: Option<BTreeMap<String, String>>,
    ports: Option<Vec<ServicePortSpec>>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct ServicePortSpec {
    name: Option<String>,
    port: Option<i32>,
    target_port: Option<serde_yaml::Value>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct WorkloadSpec {
    template: Option<PodTemplate>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct PodTemplate {
    metadata: Option<PodMetadata>,
    spec: Option<PodSpec>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct PodMetadata {
    labels: Option<BTreeMap<String, String>>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct PodSpec {
    service_account_name: Option<String>,
    volumes: Option<Vec<VolumeSpec>>,
    containers: Option<Vec<ContainerSpec>>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct ContainerSpec {
    ports: Option<Vec<ContainerPortSpec>>,
    env: Option<Vec<EnvVarSpec>>,
    env_from: Option<Vec<EnvFromSourceSpec>>,
    liveness_probe: Option<ProbeSpec>,
    readiness_probe: Option<ProbeSpec>,
    startup_probe: Option<ProbeSpec>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct ContainerPortSpec {
    container_port: Option<i32>,
    name: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct IngressSpec {
    default_backend: Option<IngressBackendSpec>,
    rules: Option<Vec<IngressRuleSpec>>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct IngressRuleSpec {
    http: Option<IngressHttpSpec>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct IngressHttpSpec {
    paths: Option<Vec<IngressPathSpec>>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct IngressPathSpec {
    backend: Option<IngressBackendSpec>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct IngressBackendSpec {
    service: Option<IngressBackendServiceSpec>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct IngressBackendServiceSpec {
    name: Option<String>,
    port: Option<ServiceBackendPortSpec>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct ServiceBackendPortSpec {
    number: Option<i32>,
    name: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct RoleBindingSpec {
    subjects: Option<Vec<SubjectSpec>>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct SubjectSpec {
    kind: Option<String>,
    name: Option<String>,
    namespace: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct VolumeSpec {
    config_map: Option<ConfigMapVolumeSource>,
    secret: Option<SecretVolumeSource>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct ConfigMapVolumeSource {
    name: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct SecretVolumeSource {
    secret_name: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct EnvVarSpec {
    value_from: Option<EnvVarSourceSpec>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct EnvVarSourceSpec {
    config_map_key_ref: Option<ConfigMapKeySelectorSpec>,
    secret_key_ref: Option<SecretKeySelectorSpec>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct ConfigMapKeySelectorSpec {
    name: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct SecretKeySelectorSpec {
    name: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct EnvFromSourceSpec {
    config_map_ref: Option<ConfigMapEnvSourceSpec>,
    secret_ref: Option<SecretEnvSourceSpec>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct ConfigMapEnvSourceSpec {
    name: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct SecretEnvSourceSpec {
    name: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct ProbeSpec {
    http_get: Option<HttpGetActionSpec>,
    tcp_socket: Option<TcpSocketActionSpec>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct HttpGetActionSpec {
    port: Option<serde_yaml::Value>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct TcpSocketActionSpec {
    port: Option<serde_yaml::Value>,
}

pub fn load_cluster(path: &Path) -> Result<Cluster, ParseError> {
    let mut cluster = Cluster::default();

    if path.is_dir() {
        for entry in WalkDir::new(path).into_iter().filter_map(Result::ok) {
            let entry_path = entry.path();
            if entry_path.is_file() && is_manifest_file(entry_path) {
                let content = fs::read_to_string(entry_path).map_err(|source| ParseError::Io {
                    path: entry_path.display().to_string(),
                    source,
                })?;
                merge_yaml(&mut cluster, &content, &entry_path.display().to_string())?;
            }
        }
    } else {
        let content = fs::read_to_string(path).map_err(|source| ParseError::Io {
            path: path.display().to_string(),
            source,
        })?;
        merge_yaml(&mut cluster, &content, &path.display().to_string())?;
    }

    Ok(cluster)
}

pub fn load_cluster_from_str(content: &str) -> Result<Cluster, ParseError> {
    let mut cluster = Cluster::default();
    merge_yaml(&mut cluster, content, "<inline>")?;
    Ok(cluster)
}

fn is_manifest_file(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| matches!(ext, "yaml" | "yml"))
}

fn merge_yaml(cluster: &mut Cluster, content: &str, source: &str) -> Result<(), ParseError> {
    let docs = serde_yaml::Deserializer::from_str(content);
    for doc in docs {
        let manifest = Manifest::deserialize(doc).map_err(|source_err| ParseError::Yaml {
            path: source.to_string(),
            source: source_err,
        })?;

        push_manifest(cluster, manifest);
    }
    Ok(())
}

fn push_manifest(cluster: &mut Cluster, manifest: Manifest) {
    let Some(kind) = manifest.kind else {
        return;
    };

    let _api_version = manifest.api_version;
    let metadata = manifest.metadata.unwrap_or_default();
    let reference = ResourceRef {
        kind: kind.clone(),
        name: metadata.name.unwrap_or_else(|| "unknown".to_string()),
        namespace: metadata
            .namespace
            .unwrap_or_else(|| default_namespace_for_kind(kind.as_str())),
    };

    match kind.as_str() {
        "Service" => {
            let spec: ServiceSpec = deserialize_spec(manifest.spec);
            cluster.services.push(Service {
                reference,
                selector: spec.selector.unwrap_or_default(),
                ports: spec
                    .ports
                    .unwrap_or_default()
                    .into_iter()
                    .map(|port| ServicePort {
                        name: port.name,
                        port: port.port.unwrap_or(0),
                        target_port: parse_target_port(port.target_port),
                    })
                    .collect(),
            });
        }
        "Namespace" => {
            cluster.namespaces.push(Namespace { reference });
        }
        "ConfigMap" => {
            cluster.config_maps.push(ConfigMap { reference });
        }
        "Secret" => {
            cluster.secrets.push(Secret { reference });
        }
        "Deployment" => {
            if let Some(workload) = parse_workload(reference, manifest.spec) {
                cluster.deployments.push(Deployment { workload });
            }
        }
        "StatefulSet" => {
            if let Some(workload) = parse_workload(reference, manifest.spec) {
                cluster.stateful_sets.push(StatefulSet { workload });
            }
        }
        "DaemonSet" => {
            if let Some(workload) = parse_workload(reference, manifest.spec) {
                cluster.daemon_sets.push(DaemonSet { workload });
            }
        }
        "Ingress" => {
            let spec: IngressSpec = deserialize_spec(manifest.spec);
            cluster.ingresses.push(Ingress {
                reference,
                backends: parse_ingress_backends(spec),
            });
        }
        "ServiceAccount" => {
            cluster.service_accounts.push(ServiceAccount { reference });
        }
        "RoleBinding" => {
            let spec: RoleBindingSpec = deserialize_spec(manifest.spec);
            cluster.role_bindings.push(RoleBinding {
                reference,
                service_account_subjects: parse_subjects(spec.subjects),
            });
        }
        "ClusterRoleBinding" => {
            let spec: RoleBindingSpec = deserialize_spec(manifest.spec);
            cluster.cluster_role_bindings.push(ClusterRoleBinding {
                reference,
                service_account_subjects: parse_subjects(spec.subjects),
            });
        }
        _ => {}
    }
}

fn parse_workload(
    reference: ResourceRef,
    spec_value: Option<serde_yaml::Value>,
) -> Option<Workload> {
    let spec: WorkloadSpec = deserialize_spec(spec_value);
    let template = spec.template?;
    let pod_metadata = template.metadata.unwrap_or_default();
    let pod_spec = template.spec.unwrap_or_default();

    let mut container_ports = Vec::new();
    let mut probe_ports = Vec::new();
    let mut referenced_config_maps = Vec::new();
    let mut referenced_secrets = Vec::new();

    for volume in pod_spec.volumes.unwrap_or_default() {
        if let Some(config_map) = volume.config_map.and_then(|source| source.name) {
            referenced_config_maps.push(config_map);
        }
        if let Some(secret_name) = volume.secret.and_then(|source| source.secret_name) {
            referenced_secrets.push(secret_name);
        }
    }

    if let Some(containers) = pod_spec.containers {
        for container in containers {
            for port in container.ports.unwrap_or_default() {
                if let Some(container_port) = port.container_port {
                    container_ports.push(ContainerPort {
                        port: container_port,
                        name: port.name,
                    });
                }
            }

            for env_var in container.env.unwrap_or_default() {
                if let Some(value_from) = env_var.value_from {
                    if let Some(name) = value_from.config_map_key_ref.and_then(|item| item.name) {
                        referenced_config_maps.push(name);
                    }
                    if let Some(name) = value_from.secret_key_ref.and_then(|item| item.name) {
                        referenced_secrets.push(name);
                    }
                }
            }

            for env_source in container.env_from.unwrap_or_default() {
                if let Some(name) = env_source.config_map_ref.and_then(|item| item.name) {
                    referenced_config_maps.push(name);
                }
                if let Some(name) = env_source.secret_ref.and_then(|item| item.name) {
                    referenced_secrets.push(name);
                }
            }

            for probe in [
                container.liveness_probe,
                container.readiness_probe,
                container.startup_probe,
            ] {
                if let Some(port) = parse_probe_port(probe) {
                    probe_ports.push(port);
                }
            }
        }
    }

    referenced_config_maps.sort();
    referenced_config_maps.dedup();
    referenced_secrets.sort();
    referenced_secrets.dedup();

    Some(Workload {
        reference,
        pod_labels: pod_metadata.labels.unwrap_or_default(),
        container_ports,
        probe_ports,
        referenced_config_maps,
        referenced_secrets,
        service_account_name: pod_spec.service_account_name,
    })
}

fn parse_ingress_backends(spec: IngressSpec) -> Vec<IngressBackend> {
    let mut result = Vec::new();

    if let Some(default_backend) = spec.default_backend {
        push_ingress_backend(&mut result, default_backend);
    }

    for rule in spec.rules.unwrap_or_default() {
        if let Some(http) = rule.http {
            for path in http.paths.unwrap_or_default() {
                if let Some(backend) = path.backend {
                    push_ingress_backend(&mut result, backend);
                }
            }
        }
    }

    result
}

fn push_ingress_backend(result: &mut Vec<IngressBackend>, backend: IngressBackendSpec) {
    if let Some(service) = backend.service {
        result.push(IngressBackend {
            service_name: service.name.unwrap_or_else(|| "unknown".to_string()),
            service_port: service.port.and_then(parse_backend_port),
        });
    }
}

fn parse_backend_port(port: ServiceBackendPortSpec) -> Option<TargetPort> {
    if let Some(number) = port.number {
        return Some(TargetPort::Number(number));
    }
    port.name.map(TargetPort::Name)
}

fn parse_subjects(subjects: Option<Vec<SubjectSpec>>) -> Vec<ServiceAccountSubject> {
    subjects
        .unwrap_or_default()
        .into_iter()
        .filter_map(|subject| {
            let kind = subject.kind.unwrap_or_default();
            if kind != "ServiceAccount" {
                return None;
            }

            let name = subject.name?;
            Some(ServiceAccountSubject {
                name,
                namespace: subject.namespace,
            })
        })
        .collect()
}

fn parse_target_port(value: Option<serde_yaml::Value>) -> Option<TargetPort> {
    let value = value?;

    match value {
        serde_yaml::Value::Number(number) => {
            let value_i64 = number.as_i64()?;
            i32::try_from(value_i64).ok().map(TargetPort::Number)
        }
        serde_yaml::Value::String(text) => Some(TargetPort::Name(text)),
        _ => None,
    }
}

fn deserialize_spec<T>(spec: Option<serde_yaml::Value>) -> T
where
    T: for<'de> Deserialize<'de> + Default,
{
    spec.and_then(|value| serde_yaml::from_value(value).ok())
        .unwrap_or_default()
}

fn parse_probe_port(probe: Option<ProbeSpec>) -> Option<TargetPort> {
    let probe = probe?;
    if let Some(http_get) = probe.http_get {
        return parse_target_port(http_get.port);
    }
    if let Some(tcp_socket) = probe.tcp_socket {
        return parse_target_port(tcp_socket.port);
    }
    None
}

fn default_namespace_for_kind(kind: &str) -> String {
    if kind == "Namespace" {
        return "".to_string();
    }
    "default".to_string()
}
