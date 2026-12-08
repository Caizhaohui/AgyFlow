use std::{fs, path::PathBuf};

use serde::{Deserialize, Serialize};

use crate::config::Config;

#[derive(Deserialize)]
struct Manifest {
    schema: String,
    version: u32,
    deployed_runtime_path: PathBuf,
    framework_id: String,
    controller_policy: String,
}

#[derive(Serialize)]
pub struct Runtime {
    pub root: Option<PathBuf>,
    pub binding: &'static str,
    pub compatibility: &'static str,
    pub ownership: &'static str,
    pub session: &'static str,
    pub active_task: &'static str,
    pub worker: &'static str,
    pub blocked_reason: &'static str,
}

impl Runtime {
    pub fn inspect(config: &Config, manifest: Option<&str>) -> Self {
        let root = verified_root(config, manifest);
        Self {
            binding: if root.is_some() { "PASS" } else { "FAIL" },
            blocked_reason: if root.is_some() {
                "No verified project-scoped, side-effect-free state and ownership interface"
            } else {
                "Authoritative runtime binding is unavailable or incompatible"
            },
            root,
            compatibility: "UNVERIFIED",
            ownership: "UNVERIFIED",
            session: "UNVERIFIED",
            active_task: "UNVERIFIED",
            worker: "UNVERIFIED",
        }
    }
}

fn verified_root(config: &Config, manifest: Option<&str>) -> Option<PathBuf> {
    let manifest: Manifest = serde_saphyr::from_str(manifest?).ok()?;
    if manifest.schema != "v4.runtime-binding"
        || manifest.version != 1
        || manifest.framework_id != "ANTIGRAVITY_MULTI_AGENT_V4"
        || manifest.controller_policy != "STRICT_ANTIGRAVITY_CONTROLLER"
        || !manifest.deployed_runtime_path.is_absolute()
    {
        return None;
    }
    let root = fs::canonicalize(manifest.deployed_runtime_path).ok()?;
    if let Some(configured) = &config.runtime_dir
        && fs::canonicalize(configured).ok()? != root
    {
        return None;
    }
    [
        "scripts/oma_cli.py",
        "scripts/oma_runtime.py",
        "src/oma/lease.py",
    ]
    .into_iter()
    .all(|file| root.join(file).is_file())
    .then_some(root)
}
