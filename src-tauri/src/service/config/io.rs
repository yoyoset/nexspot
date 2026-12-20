use super::types::AppConfig;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

pub fn load(config_path: &Path) -> AppConfig {
    if let Ok(content) = fs::read_to_string(config_path) {
        if let Ok(mut config) = serde_json::from_str::<AppConfig>(&content) {
            // 2. Backwards compatibility for other fields
            if !content.contains("vello_advanced_effects") {
                config.vello_advanced_effects = true;
            }
            return config;
        }
    }
    // Fallback
    AppConfig::default()
}

pub fn save(config_path: &Path, config: &AppConfig) -> anyhow::Result<()> {
    if let Some(parent) = config_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let content = serde_json::to_string_pretty(config)?;
    let tmp_path = config_path.with_extension("json.tmp");
    fs::write(&tmp_path, &content)?;
    if let Err(_rename_err) = fs::rename(&tmp_path, config_path) {
        // Windows 下目标文件被杀软/索引句柄短暂锁住时 rename 可能失败，回退直接覆盖并清理临时文件
        let write_res = fs::write(config_path, &content);
        let _ = fs::remove_file(&tmp_path);
        write_res?;
    }
    Ok(())
}

pub fn resolve_save_path(app: &AppHandle, config: &AppConfig) -> PathBuf {
    let path = &config.save_path;
    if path.is_empty() {
        app.path()
            .app_data_dir()
            .unwrap_or_default()
            .join("captures")
    } else {
        // If it's a relative path starting with 'captures' or similar,
        // we might want it in the app data dir, but if the user specifically
        // typing a string, let's respect it as relative to the CWD for developers.
        // For now, we keep the absolute resolve but allow standard PathBuf behavior.
        PathBuf::from(path)
    }
}

pub fn resolve_fonts_path(app: &AppHandle) -> PathBuf {
    app.path().app_data_dir().unwrap_or_default().join("fonts")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_save_and_legacy_config_compat_for_ai_defaults() {
        let tmp_dir = std::env::temp_dir().join(format!("nexspot_cfg_test_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&tmp_dir).unwrap();
        let cfg_path = tmp_dir.join("config.json");

        // 1. 旧版无 ai 字段的 config.json 自动回填 OpenCode Go + deepseek-v4.1-flash 默认值
        fs::write(&cfg_path, r#"{"language":"zh","selection_engine":"gdi"}"#).unwrap();
        let loaded = load(&cfg_path);
        assert_eq!(
            loaded.ai.base_url,
            "https://opencode.ai/inference/go/openai/v1"
        );
        assert_eq!(loaded.ai.model, "deepseek-v4.1-flash");
        assert_eq!(loaded.ai.target_lang, "简体中文");

        // 2. 原子落盘后不残留 .json.tmp 临时文件且能完整读回
        let mut updated = loaded;
        updated.ai.api_key = "oc_sk_test_dummy".to_string();
        save(&cfg_path, &updated).unwrap();
        assert!(!cfg_path.with_extension("json.tmp").exists());

        let reloaded = load(&cfg_path);
        assert_eq!(reloaded.ai.api_key, "oc_sk_test_dummy");
        let _ = fs::remove_dir_all(&tmp_dir);
    }
}
