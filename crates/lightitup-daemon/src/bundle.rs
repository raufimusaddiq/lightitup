use std::fs;
use std::path::{Component, Path, PathBuf};

use lightitup_protocol::WidgetManifest;
use lightitup_sources::{decode_b64, encode_b64};
use serde::{Deserialize, Serialize};

use crate::DaemonError;

pub const BUNDLE_FORMAT: &str = "lightitup-bundle-v1";
const MAX_BUNDLE_FILE_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BundleFileEntry {
    pub path: String,
    pub content_base64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiupBundleArchive {
    pub format: String,
    pub id: String,
    pub name: String,
    pub version: String,
    pub files: Vec<BundleFileEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BundleReport {
    pub id: String,
    pub name: String,
    pub file_count: usize,
    pub path: String,
}

/// Packages a validated widget directory into a portable JSON `.liup` archive.
pub fn export_liup_bundle(widget_dir: &Path, out_file: &Path) -> Result<BundleReport, DaemonError> {
    let manifest_raw = fs::read_to_string(widget_dir.join("widget.toml"))
        .map_err(|e| DaemonError::Runtime(format!("missing `widget.toml`: {e}")))?;
    let manifest = WidgetManifest::from_toml_str(&manifest_raw)
        .map_err(|e| DaemonError::Runtime(format!("invalid widget manifest: {e}")))?;

    let mut files = Vec::new();
    collect_files_recursive(widget_dir, widget_dir, &mut files)?;
    files.sort_by(|a, b| a.path.cmp(&b.path));

    let archive = LiupBundleArchive {
        format: BUNDLE_FORMAT.to_string(),
        id: manifest.id.clone(),
        name: manifest.name.clone(),
        version: manifest.version,
        files,
    };

    if let Some(parent) = out_file.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(&archive)?;
    fs::write(out_file, json)?;

    Ok(BundleReport {
        id: archive.id,
        name: archive.name,
        file_count: archive.files.len(),
        path: out_file.to_string_lossy().into_owned(),
    })
}

/// Imports a `.liup` archive into `dest_dir` after validating every entry against path traversal.
pub fn import_liup_bundle(liup_file: &Path, dest_dir: &Path) -> Result<BundleReport, DaemonError> {
    let raw = fs::read_to_string(liup_file)?;
    let archive: LiupBundleArchive = serde_json::from_str(&raw)?;
    if archive.format != BUNDLE_FORMAT {
        return Err(DaemonError::Runtime(format!(
            "unsupported bundle format `{}` (expected `{BUNDLE_FORMAT}`)",
            archive.format
        )));
    }

    // Validate EVERY path before touching disk so partial malicious archives never extract.
    let mut validated: Vec<(PathBuf, Vec<u8>)> = Vec::with_capacity(archive.files.len());
    for entry in &archive.files {
        let rel = validate_relative_bundle_path(&entry.path)?;
        let bytes = decode_b64(&entry.content_base64)
            .map_err(|e| DaemonError::Runtime(format!("invalid base64 for `{}`: {e}", entry.path)))?;
        if bytes.len() as u64 > MAX_BUNDLE_FILE_BYTES {
            return Err(DaemonError::Runtime(format!(
                "bundle file `{}` exceeds {} MB limit",
                entry.path,
                MAX_BUNDLE_FILE_BYTES / (1024 * 1024)
            )));
        }
        validated.push((dest_dir.join(rel), bytes));
    }

    fs::create_dir_all(dest_dir)?;
    for (target, bytes) in &validated {
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(target, bytes)?;
    }

    Ok(BundleReport {
        id: archive.id,
        name: archive.name,
        file_count: validated.len(),
        path: dest_dir.to_string_lossy().into_owned(),
    })
}

fn validate_relative_bundle_path(raw: &str) -> Result<PathBuf, DaemonError> {
    let normalized = raw.replace('\\', "/");
    let p = Path::new(&normalized);
    let mut clean = PathBuf::new();
    for comp in p.components() {
        match comp {
            Component::Normal(seg) => clean.push(seg),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(DaemonError::Runtime(format!(
                    "rejected unsafe path inside `.liup` bundle: `{raw}`"
                )));
            }
        }
    }
    if clean.as_os_str().is_empty() {
        return Err(DaemonError::Runtime(
            "rejected empty path inside `.liup` bundle".into(),
        ));
    }
    Ok(clean)
}

fn collect_files_recursive(
    root: &Path,
    dir: &Path,
    out: &mut Vec<BundleFileEntry>,
) -> Result<(), DaemonError> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.starts_with('.') || name_str == "target" || name_str == "node_modules" {
            continue;
        }
        let meta = entry.metadata()?;
        if meta.is_dir() {
            collect_files_recursive(root, &path, out)?;
        } else if meta.is_file() {
            if meta.len() > MAX_BUNDLE_FILE_BYTES {
                return Err(DaemonError::Runtime(format!(
                    "bundle file `{}` exceeds {} MB limit",
                    path.display(),
                    MAX_BUNDLE_FILE_BYTES / (1024 * 1024)
                )));
            }
            let rel = path
                .strip_prefix(root)
                .map_err(|e| DaemonError::Runtime(e.to_string()))?
                .to_string_lossy()
                .replace('\\', "/");
            let bytes = fs::read(&path)?;
            out.push(BundleFileEntry {
                path: rel,
                content_base64: encode_b64(&bytes),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exports_and_imports_bundle_and_rejects_path_traversal() {
        let nonce = chrono::Local::now().timestamp_nanos_opt().unwrap_or(1);
        let base = std::env::temp_dir().join(format!("lightitup-bundle-test-{nonce}"));
        let src_dir = base.join("src");
        let dst_dir = base.join("dst");
        let liup_path = base.join("clock.liup");
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(src_dir.join("src")).unwrap();

        fs::write(
            src_dir.join("widget.toml"),
            "id = \"clock\"\nname = \"Clock\"\nentry = \"src/widget.json\"\nruntime = \"declarative\"\n",
        )
        .unwrap();
        fs::write(
            src_dir.join("src/widget.json"),
            r#"{"kind":"Box","style":{"width":120,"height":40}}"#,
        )
        .unwrap();

        let exp = export_liup_bundle(&src_dir, &liup_path).expect("export .liup should pass");
        assert_eq!(exp.id, "clock");
        assert!(exp.file_count >= 2);

        let imp = import_liup_bundle(&liup_path, &dst_dir).expect("import .liup should pass");
        assert_eq!(imp.id, "clock");
        assert!(dst_dir.join("widget.toml").exists());
        assert!(dst_dir.join("src/widget.json").exists());

        // Verify path-traversal rejection.
        let evil_liup = base.join("evil.liup");
        let evil = LiupBundleArchive {
            format: BUNDLE_FORMAT.into(),
            id: "evil".into(),
            name: "Evil".into(),
            version: "0.1.0".into(),
            files: vec![BundleFileEntry {
                path: "../escape.txt".into(),
                content_base64: encode_b64(b"pwn"),
            }],
        };
        fs::write(&evil_liup, serde_json::to_string(&evil).unwrap()).unwrap();
        let err = import_liup_bundle(&evil_liup, &dst_dir).expect_err("traversal must fail");
        assert!(err.to_string().contains("unsafe path"));

        let _ = fs::remove_dir_all(&base);
    }
}
