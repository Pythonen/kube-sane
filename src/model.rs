use std::collections::BTreeMap;

#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd)]
pub struct ResourceRef {
    pub kind: String,
    pub name: String,
    pub namespace: String,
}

impl ResourceRef {
    pub fn display(&self) -> String {
        format!("{}/{} {}", self.kind, self.name, self.namespace)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Cluster {
    pub namespaces: Vec<Namespace>,
    pub config_maps: Vec<ConfigMap>,
    pub secrets: Vec<Secret>,
    pub services: Vec<Service>,
    pub deployments: Vec<Deployment>,
    pub stateful_sets: Vec<StatefulSet>,
    pub daemon_sets: Vec<DaemonSet>,
    pub ingresses: Vec<Ingress>,
    pub service_accounts: Vec<ServiceAccount>,
    pub role_bindings: Vec<RoleBinding>,
    pub cluster_role_bindings: Vec<ClusterRoleBinding>,
}

#[derive(Debug, Clone)]
pub struct Service {
    pub reference: ResourceRef,
    pub selector: BTreeMap<String, String>,
    pub ports: Vec<ServicePort>,
}

#[derive(Debug, Clone)]
pub struct ServicePort {
    pub name: Option<String>,
    pub port: i32,
    pub target_port: Option<TargetPort>,
}

#[derive(Debug, Clone)]
pub struct Namespace {
    pub reference: ResourceRef,
}

#[derive(Debug, Clone)]
pub struct ConfigMap {
    pub reference: ResourceRef,
}

#[derive(Debug, Clone)]
pub struct Secret {
    pub reference: ResourceRef,
}

#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd)]
pub enum TargetPort {
    Number(i32),
    Name(String),
}

#[derive(Debug, Clone)]
pub struct Workload {
    pub reference: ResourceRef,
    pub pod_labels: BTreeMap<String, String>,
    pub container_ports: Vec<ContainerPort>,
    pub probe_ports: Vec<TargetPort>,
    pub referenced_config_maps: Vec<String>,
    pub referenced_secrets: Vec<String>,
    pub service_account_name: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ContainerPort {
    pub port: i32,
    pub name: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Deployment {
    pub workload: Workload,
}

#[derive(Debug, Clone)]
pub struct StatefulSet {
    pub workload: Workload,
}

#[derive(Debug, Clone)]
pub struct DaemonSet {
    pub workload: Workload,
}

#[derive(Debug, Clone)]
pub struct Ingress {
    pub reference: ResourceRef,
    pub backends: Vec<IngressBackend>,
}

#[derive(Debug, Clone)]
pub struct IngressBackend {
    pub service_name: String,
    pub service_port: Option<TargetPort>,
}

#[derive(Debug, Clone)]
pub struct ServiceAccount {
    pub reference: ResourceRef,
}

#[derive(Debug, Clone)]
pub struct RoleBinding {
    pub reference: ResourceRef,
    pub service_account_subjects: Vec<ServiceAccountSubject>,
}

#[derive(Debug, Clone)]
pub struct ClusterRoleBinding {
    pub reference: ResourceRef,
    pub service_account_subjects: Vec<ServiceAccountSubject>,
}

#[derive(Debug, Clone)]
pub struct ServiceAccountSubject {
    pub name: String,
    pub namespace: Option<String>,
}

impl Cluster {
    pub fn workloads(&self) -> impl Iterator<Item = &Workload> {
        self.deployments
            .iter()
            .map(|item| &item.workload)
            .chain(self.stateful_sets.iter().map(|item| &item.workload))
            .chain(self.daemon_sets.iter().map(|item| &item.workload))
    }
}
