use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::{config::Config, platform};

#[derive(Deserialize)]
struct Manifest {
    schema: String,
    version: u32,
    deployed_runtime_path: PathBuf,
    framework_id: String,
    controller_policy: String,
    release_revision: String,
    audited_code_revision: String,
}

#[derive(Serialize)]
pub struct Runtime {
    pub root: Option<PathBuf>,
    pub release_revision: Option<String>,
    pub audited_code_revision: Option<String>,
    pub binding: &'static str,
    pub compatibility: &'static str,
    pub ownership: &'static str,
    pub session: &'static str,
    pub active_task: &'static str,
    pub worker: &'static str,
    pub blocked_reason: &'static str,
}

#[derive(Clone)]
struct VerifiedRuntime {
    root: PathBuf,
    release_revision: String,
    audited_code_revision: String,
}

impl Runtime {
    pub fn inspect(config: &Config, manifest: Option<&str>) -> Self {
        let verified = verified_runtime(config, manifest);
        Self {
            binding: if verified.is_ok() { "PASS" } else { "FAIL" },
            blocked_reason: match &verified {
                Ok(_) => {
                    "No verified project-scoped, side-effect-free state and ownership interface"
                }
                Err(reason) => *reason,
            },
            root: verified.as_ref().ok().map(|runtime| runtime.root.clone()),
            release_revision: verified
                .as_ref()
                .ok()
                .map(|runtime| runtime.release_revision.clone()),
            audited_code_revision: verified
                .as_ref()
                .ok()
                .map(|runtime| runtime.audited_code_revision.clone()),
            compatibility: "UNVERIFIED",
            ownership: "UNVERIFIED",
            session: "UNVERIFIED",
            active_task: "UNVERIFIED",
            worker: "UNVERIFIED",
        }
    }
}

fn valid_revision(value: &str) -> bool {
    matches!(value.len(), 40 | 64) && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn verified_runtime(
    config: &Config,
    manifest: Option<&str>,
) -> Result<VerifiedRuntime, &'static str> {
    let manifest = manifest.ok_or("Runtime binding manifest is unavailable")?;
    let manifest: Manifest =
        serde_saphyr::from_str(manifest).map_err(|_| "Runtime binding manifest is malformed")?;
    if manifest.schema != "v4.runtime-binding"
        || manifest.version != 1
        || manifest.framework_id != "ANTIGRAVITY_MULTI_AGENT_V4"
        || manifest.controller_policy != "STRICT_ANTIGRAVITY_CONTROLLER"
        || !platform::external_absolute_path_ok(&manifest.deployed_runtime_path)
        || !valid_revision(&manifest.release_revision)
        || !valid_revision(&manifest.audited_code_revision)
    {
        return Err("Runtime binding manifest is incompatible with V4.2");
    }
    let configured_root = manifest.deployed_runtime_path.clone();
    let root = platform::canonicalize(&configured_root)
        .map_err(|_| "Deployed runtime path is unavailable")?;
    if !platform::same_path(&root, &configured_root) {
        return Err("Deployed runtime path is not an absolute canonical path");
    }
    if let Some(configured) = &config.runtime_dir
        && !platform::same_path(
            &platform::canonicalize(configured)
                .map_err(|_| "Configured runtime path is unavailable")?,
            &root,
        )
    {
        return Err("Configured runtime path differs from the runtime binding");
    }
    if ![
        "scripts/oma_cli.py",
        "scripts/oma_runtime.py",
        "src/oma/lease.py",
    ]
    .into_iter()
    .all(|file| {
        platform::open_file_path(&root.join(file))
            .map(|handle| handle.is_regular())
            .unwrap_or(false)
    }) {
        return Err("Runtime entry points are missing or not regular files");
    }
    Ok(VerifiedRuntime {
        root,
        release_revision: manifest.release_revision,
        audited_code_revision: manifest.audited_code_revision,
    })
}
