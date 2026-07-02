//! プリセットのファイルベースリポジトリ。

use std::{fs, io, path::Path};

use uuid::Uuid;

use crate::{
    app_state::{OverlayState, Preset, PresetSummary},
    storage,
};

pub fn list() -> io::Result<Vec<PresetSummary>> {
    list_from(&storage::app_data_dir())
}

pub fn list_from(base: &Path) -> io::Result<Vec<PresetSummary>> {
    let dir = storage::presets_dir_from(base);
    if !dir.exists() {
        return Ok(Vec::new());
    }

    let mut summaries = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        match storage::read_json::<Preset>(&path) {
            Ok(preset) => summaries.push(preset.summary()),
            Err(error) => eprintln!("failed to read preset {}: {error}", path.display()),
        }
    }

    summaries.sort_by(|a, b| {
        b.updated_at
            .cmp(&a.updated_at)
            .then_with(|| a.name.cmp(&b.name))
    });
    Ok(summaries)
}

pub fn create(name: Option<String>, overlay: OverlayState) -> io::Result<Preset> {
    create_in(&storage::app_data_dir(), name, overlay)
}

pub fn create_in(base: &Path, name: Option<String>, overlay: OverlayState) -> io::Result<Preset> {
    let now = now_epoch_secs();
    let preset = Preset {
        id: Uuid::new_v4().to_string(),
        name: normalize_name(name),
        created_at: now,
        updated_at: now,
        overlay,
    };
    save_to(base, &preset)?;
    Ok(preset)
}

pub fn read(id: &str) -> io::Result<Option<Preset>> {
    read_from(&storage::app_data_dir(), id)
}

pub fn read_from(base: &Path, id: &str) -> io::Result<Option<Preset>> {
    let path = preset_path(base, id)?;
    if !path.exists() {
        return Ok(None);
    }
    storage::read_json(&path).map(Some)
}

pub fn rename(id: &str, name: String) -> io::Result<Option<Preset>> {
    rename_in(&storage::app_data_dir(), id, name)
}

pub fn rename_in(base: &Path, id: &str, name: String) -> io::Result<Option<Preset>> {
    let Some(mut preset) = read_from(base, id)? else {
        return Ok(None);
    };
    preset.name = normalize_name(Some(name));
    preset.updated_at = now_epoch_secs();
    save_to(base, &preset)?;
    Ok(Some(preset))
}

pub fn delete(id: &str) -> io::Result<bool> {
    delete_from(&storage::app_data_dir(), id)
}

pub fn delete_from(base: &Path, id: &str) -> io::Result<bool> {
    let path = preset_path(base, id)?;
    if !path.exists() {
        return Ok(false);
    }
    fs::remove_file(path)?;
    Ok(true)
}

pub fn import(preset: Preset, name_override: Option<String>) -> io::Result<Preset> {
    import_into(&storage::app_data_dir(), preset, name_override)
}

pub fn import_into(
    base: &Path,
    preset: Preset,
    name_override: Option<String>,
) -> io::Result<Preset> {
    let now = now_epoch_secs();
    let imported = Preset {
        id: Uuid::new_v4().to_string(),
        name: normalize_name(name_override.or(Some(preset.name))),
        created_at: now,
        updated_at: now,
        overlay: preset.overlay,
    };
    save_to(base, &imported)?;
    Ok(imported)
}

fn save_to(base: &Path, preset: &Preset) -> io::Result<()> {
    let path = preset_path(base, &preset.id)?;
    storage::write_json(&path, preset)
}

fn preset_path(base: &Path, id: &str) -> io::Result<std::path::PathBuf> {
    validate_id(id)?;
    Ok(storage::presets_dir_from(base).join(format!("{id}.json")))
}

fn validate_id(id: &str) -> io::Result<()> {
    Uuid::parse_str(id)
        .map(|_| ())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "invalid preset id"))
}

fn normalize_name(name: Option<String>) -> String {
    let trimmed = name.unwrap_or_default().trim().to_string();
    let value = if trimmed.is_empty() {
        "Untitled Preset".to_string()
    } else {
        trimmed
    };
    value.chars().take(80).collect()
}

fn now_epoch_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use std::env;

    use super::*;

    fn temp_base() -> std::path::PathBuf {
        env::temp_dir().join(format!(
            "composition-overlay-preset-test-{}",
            Uuid::new_v4()
        ))
    }

    #[test]
    fn creates_renames_imports_and_deletes_preset() {
        let base = temp_base();
        let preset = create_in(&base, Some("Sketch".into()), OverlayState::default()).unwrap();
        assert_eq!(list_from(&base).unwrap().len(), 1);

        let renamed = rename_in(&base, &preset.id, "Storyboard".into())
            .unwrap()
            .unwrap();
        assert_eq!(renamed.name, "Storyboard");

        let imported = import_into(&base, renamed, Some("Imported".into())).unwrap();
        assert_ne!(imported.id, preset.id);
        assert_eq!(list_from(&base).unwrap().len(), 2);

        assert!(delete_from(&base, &preset.id).unwrap());
        assert!(!delete_from(&base, &preset.id).unwrap());
        let _ = fs::remove_dir_all(base);
    }
}
