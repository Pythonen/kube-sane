use crate::model::{Cluster, ResourceRef, TargetPort};

#[derive(Debug, Clone)]
pub struct ServiceToWorkloadEdge {
    pub service: ResourceRef,
    pub workload: ResourceRef,
}

#[derive(Debug, Clone)]
pub struct IngressToServiceEdge {
    pub ingress: ResourceRef,
    pub service: ResourceRef,
    pub requested_port: Option<TargetPort>,
}

#[derive(Debug, Clone)]
pub struct WorkloadToServiceAccountEdge {
    pub workload: ResourceRef,
    pub service_account: ResourceRef,
}

#[derive(Debug, Clone)]
pub struct RbacToServiceAccountEdge {
    pub binding: ResourceRef,
    pub service_account: ResourceRef,
}

#[derive(Debug, Clone)]
pub struct WorkloadToConfigMapEdge {
    pub workload: ResourceRef,
    pub config_map: ResourceRef,
}

#[derive(Debug, Clone)]
pub struct WorkloadToSecretEdge {
    pub workload: ResourceRef,
    pub secret: ResourceRef,
}

#[derive(Debug, Clone)]
pub struct WorkloadProbePortEdge {
    pub workload: ResourceRef,
    pub probe_port: TargetPort,
}

#[derive(Debug, Clone, Default)]
pub struct CrossResourceGraph {
    pub service_to_workload: Vec<ServiceToWorkloadEdge>,
    pub ingress_to_service: Vec<IngressToServiceEdge>,
    pub workload_to_service_account: Vec<WorkloadToServiceAccountEdge>,
    pub rbac_to_service_account: Vec<RbacToServiceAccountEdge>,
    pub workload_to_config_map: Vec<WorkloadToConfigMapEdge>,
    pub workload_to_secret: Vec<WorkloadToSecretEdge>,
    pub workload_probe_ports: Vec<WorkloadProbePortEdge>,
}

pub fn build(cluster: &Cluster) -> CrossResourceGraph {
    let mut graph = CrossResourceGraph::default();

    for service in &cluster.services {
        if service.selector.is_empty() {
            continue;
        }

        for workload in cluster.workloads() {
            if workload.reference.namespace != service.reference.namespace {
                continue;
            }

            if selector_matches(&service.selector, &workload.pod_labels) {
                graph.service_to_workload.push(ServiceToWorkloadEdge {
                    service: service.reference.clone(),
                    workload: workload.reference.clone(),
                });
            }
        }
    }

    for ingress in &cluster.ingresses {
        for backend in &ingress.backends {
            graph.ingress_to_service.push(IngressToServiceEdge {
                ingress: ingress.reference.clone(),
                service: ResourceRef {
                    kind: "Service".to_string(),
                    name: backend.service_name.clone(),
                    namespace: ingress.reference.namespace.clone(),
                },
                requested_port: backend.service_port.clone(),
            });
        }
    }

    for workload in cluster.workloads() {
        if let Some(name) = &workload.service_account_name {
            graph
                .workload_to_service_account
                .push(WorkloadToServiceAccountEdge {
                    workload: workload.reference.clone(),
                    service_account: ResourceRef {
                        kind: "ServiceAccount".to_string(),
                        name: name.clone(),
                        namespace: workload.reference.namespace.clone(),
                    },
                });
        }

        for name in &workload.referenced_config_maps {
            graph.workload_to_config_map.push(WorkloadToConfigMapEdge {
                workload: workload.reference.clone(),
                config_map: ResourceRef {
                    kind: "ConfigMap".to_string(),
                    name: name.clone(),
                    namespace: workload.reference.namespace.clone(),
                },
            });
        }

        for name in &workload.referenced_secrets {
            graph.workload_to_secret.push(WorkloadToSecretEdge {
                workload: workload.reference.clone(),
                secret: ResourceRef {
                    kind: "Secret".to_string(),
                    name: name.clone(),
                    namespace: workload.reference.namespace.clone(),
                },
            });
        }

        for probe_port in &workload.probe_ports {
            graph.workload_probe_ports.push(WorkloadProbePortEdge {
                workload: workload.reference.clone(),
                probe_port: probe_port.clone(),
            });
        }
    }

    for binding in &cluster.role_bindings {
        for subject in &binding.service_account_subjects {
            graph
                .rbac_to_service_account
                .push(RbacToServiceAccountEdge {
                    binding: binding.reference.clone(),
                    service_account: ResourceRef {
                        kind: "ServiceAccount".to_string(),
                        name: subject.name.clone(),
                        namespace: subject
                            .namespace
                            .clone()
                            .unwrap_or_else(|| binding.reference.namespace.clone()),
                    },
                });
        }
    }

    for binding in &cluster.cluster_role_bindings {
        for subject in &binding.service_account_subjects {
            graph
                .rbac_to_service_account
                .push(RbacToServiceAccountEdge {
                    binding: binding.reference.clone(),
                    service_account: ResourceRef {
                        kind: "ServiceAccount".to_string(),
                        name: subject.name.clone(),
                        namespace: subject
                            .namespace
                            .clone()
                            .unwrap_or_else(|| "default".to_string()),
                    },
                });
        }
    }

    graph
}

fn selector_matches(
    selector: &std::collections::BTreeMap<String, String>,
    labels: &std::collections::BTreeMap<String, String>,
) -> bool {
    selector
        .iter()
        .all(|(key, value)| labels.get(key) == Some(value))
}
