# kube-sane

`kube-sane` is a fast CLI that validates Kubernetes manifests using cross-resource reasoning.

It is designed to catch issues that usually slip through schema-only checks, such as broken service selectors, ingress backends, port mismatches, missing ServiceAccounts, missing ConfigMaps/Secrets, and probe port mismatches.

## Usage

Validate plain manifests:

```bash
cargo run -- ./manifests
```

Or validate using the built binary:

```bash
./target/debug/kube-sane ./manifests
```

## Helm Charts

`kube-sane` can validate Helm projects by rendering chart templates first and then running the same cross-resource checks on the rendered output.

### Basic Helm validation

```bash
cargo run -- ./chart-dir --input helm
```

### Auto-detect Helm or raw manifests

```bash
cargo run -- ./some-path --input auto
```

### Helm values and settings

```bash
cargo run -- ./chart-dir \
  --input helm \
  --values values.yaml \
  --values values-prod.yaml \
  --set image.tag=1.2.3 \
  --namespace demo \
  --kube-version 1.31.0 \
  --api-version cert-manager.io/v1
```

### Build Helm dependencies before render

Use this when charts rely on dependencies that are not yet populated under `charts/`.

```bash
cargo run -- ./chart-dir --input helm --helm-dependency-build
```

### If Helm is not installed

When `--input helm` is used (or auto-detect finds a chart), `kube-sane` requires the `helm` binary on `PATH`.

If missing, validation fails with an actionable render error.

## Handling external Secrets and ConfigMaps

Some projects intentionally reference Secrets/ConfigMaps that are created outside the rendered manifests (for example by external secret managers or platform bootstrap).

Use the missing reference controls to reduce false positives:

```bash
# default behavior: missing refs are errors
cargo run -- ./chart-dir --input helm --missing-ref-policy strict

# downgrade missing Secret/ConfigMap references to warnings
cargo run -- ./chart-dir --input helm --missing-ref-policy warn

# ignore missing Secret/ConfigMap references entirely
cargo run -- ./chart-dir --input helm --missing-ref-policy ignore
```

Allowlist specific known external resources:

```bash
cargo run -- ./chart-dir --input helm \
  --allow-missing-secret external-db-credentials \
  --allow-missing-configmap platform-defaults
```
