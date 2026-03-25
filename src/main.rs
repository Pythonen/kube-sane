use std::path::PathBuf;

use clap::Parser;
use kube_sane::rules::Finding;

#[derive(Debug, Parser)]
#[command(name = "kube-sane")]
#[command(about = "Cross-resource validator for Kubernetes manifests")]
struct Cli {
    /// Path to a manifest file or a directory
    path: PathBuf,
}

fn main() {
    let cli = Cli::parse();

    match kube_sane::check_path(&cli.path) {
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
