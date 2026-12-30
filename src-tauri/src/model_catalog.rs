use crate::config;
use crate::model_validator;
use crate::models::{bytes_to_mb, ModelKind};
use flate2::read::GzDecoder;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::Path;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

const HF_TREE_API: &str = "https://huggingface.co/api/models/TelegramMessenger/TinyASR/tree/main/models";
const HF_README_URL: &str = "https://huggingface.co/TelegramMessenger/TinyASR/raw/main/README.md";
const HF_DOWNLOAD_BASE: &str = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models";

const GH_TREE_API: &str = "https://api.github.com/repos/dkaraush/tinyasr/contents/models";
const GH_README_URL: &str = "https://raw.githubusercontent.com/dkaraush/tinyasr/refs/heads/main/README.md";
const GH_DOWNLOAD_BASE: &str = "https://raw.githubusercontent.com/dkaraush/tinyasr/main/models";

pub const DOWNLOAD_PROGRESS_EVENT: &str = "model-download-progress";

pub fn compute_file_sha256(path: &Path) -> Option<String> {
    use sha2::{Digest, Sha256};
    let mut file = File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let read_len = file.read(&mut buf).ok()?;
        if read_len == 0 {
            break;
        }
        hasher.update(&buf[..read_len]);
    }
    let digest = hasher.finalize();
    Some(digest.iter().map(|b| format!("{b:02x}")).collect())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteModelInfo {
    pub slug: String,
    pub label: String,
    pub filename: String,
    pub target_filename: String,
    pub size_label: String,
    pub size_bytes: u64,
    pub download_url: String,
    pub fallback_url: String,
    pub installed: bool,
    pub local_sha256: Option<String>,
    pub remote_sha256: Option<String>,
    pub update_available: bool,
    pub kind: ModelKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteCatalogResult {
    pub source: String,
    pub models: Vec<RemoteModelInfo>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgress {
    pub filename: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percent: f64,
    pub stage: String,
}

#[derive(Debug, Deserialize)]
struct HfEntry {
    path: String,
    #[serde(default)]
    size: u64,
    #[serde(rename = "type", default)]
    entry_type: String,
}

#[derive(Debug, Deserialize)]
struct GhEntry {
    name: String,
    #[serde(default)]
    size: u64,
    #[serde(rename = "type", default)]
    entry_type: String,
}

#[derive(Debug, Clone)]
struct ReadmeModelMeta {
    size_label: String,
    languages: Vec<String>,
}

fn build_http_client(use_system_proxy: bool) -> Result<reqwest::Client, String> {
    let mut builder = reqwest::Client::builder()
        .user_agent("Nava/0.1.0")
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(300));
    if !use_system_proxy {
        builder = builder.no_proxy();
    }
    builder.build().map_err(|err| err.to_string())
}

fn target_filename_for(filename: &str) -> String {
    if let Some(stripped) = filename.strip_suffix(".gz") {
        stripped.to_string()
    } else {
        filename.to_string()
    }
}

fn slug_from_filename(filename: &str) -> String {
    let base = target_filename_for(filename);
    base.strip_suffix(".tzf")
        .or_else(|| base.strip_suffix(".onnx"))
        .or_else(|| base.strip_suffix(".bin"))
        .or_else(|| base.strip_suffix(".tpar"))
        .unwrap_or(&base)
        .to_string()
}

fn kind_from_filename(filename: &str) -> ModelKind {
    let lower = filename.to_lowercase();
    if lower.contains("vad") || lower.ends_with(".onnx") || lower.ends_with(".onnx.gz") {
        ModelKind::Vad
    } else {
        ModelKind::Language
    }
}

fn strip_html_tags(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => output.push(ch),
            _ => {}
        }
    }
    output
        .replace("&amp;", "&")
        .replace("&nbsp;", " ")
        .trim()
        .to_string()
}

fn parse_readme_table(readme: &str) -> Vec<ReadmeModelMeta> {
    let mut groups: Vec<ReadmeModelMeta> = Vec::new();
    let lower = readme.to_lowercase();
    let mut cursor = 0;

    while let Some(rel_start) = lower[cursor..].find("<tr") {
        let tr_start = cursor + rel_start;
        let Some(rel_end) = lower[tr_start..].find("</tr>") else {
            break;
        };
        let row_html = &readme[tr_start..tr_start + rel_end + 5];
        cursor = tr_start + rel_end + 5;

        let mut cells = Vec::new();
        let row_lower = row_html.to_lowercase();
        let mut cell_cursor = 0;
        while let Some(td_rel) = row_lower[cell_cursor..].find("<td") {
            let td_open = cell_cursor + td_rel;
            let Some(gt_rel) = row_lower[td_open..].find('>') else {
                break;
            };
            let content_start = td_open + gt_rel + 1;
            let Some(close_rel) = row_lower[content_start..].find("</td>") else {
                break;
            };
            let cell_text = strip_html_tags(&row_html[content_start..content_start + close_rel]);
            cells.push(cell_text);
            cell_cursor = content_start + close_rel + 5;
        }

        if cells.len() >= 2 && cells[0].contains("MiB") {
            groups.push(ReadmeModelMeta {
                size_label: cells[0].clone(),
                languages: vec![cells[1].clone()],
            });
        } else if cells.len() >= 1 {
            if let Some(last) = groups.last_mut() {
                let candidate = cells[0].trim();
                if !candidate.is_empty() && !candidate.contains('/') {
                    last.languages.push(candidate.to_string());
                }
            }
        }
    }

    groups
}

fn known_label_map() -> HashMap<&'static str, &'static str> {
    let mut map = HashMap::new();
    map.insert("fa", "Persian (فارسی)");
    map.insert("en", "English");
    map.insert("ru", "Russian");
    map.insert("uk", "Ukrainian");
    map.insert("ar", "Arabic");
    map.insert("en-ru-uk", "English, Russian, Ukrainian");
    map.insert("zh", "Chinese (Simplified / Traditional)");
    map.insert("hi-ur-mr", "Hindi, Urdu, Marathi");
    map.insert("es-pt-it", "Spanish, Portuguese, Italian");
    map.insert("fr-de", "French, German");
    map.insert("bn", "Bengali");
    map.insert("id-ms", "Indonesian, Malay");
    map.insert("ja", "Japanese");
    map.insert("te-ta-kn-ml", "Telugu, Tamil, Kannada, Malayalam");
    map.insert("tr-az", "Turkish, Azerbaijani");
    map.insert("yue", "Cantonese");
    map.insert("vi", "Vietnamese");
    map.insert("ko", "Korean");
    map.insert("th-lo", "Thai, Lao");
    map.insert("am", "Amharic");
    map.insert("my", "Burmese");
    map.insert("pl-cs-sk", "Polish, Czech, Slovak");
    map.insert("uz", "Uzbek");
    map.insert("ro-sq", "Romanian, Albanian");
    map.insert("km", "Khmer");
    map.insert("kk-ky", "Kazakh, Kyrgyz");
    map.insert("ku", "Kurdish (Kurmanji / Sorani)");
    map.insert("el", "Greek");
    map.insert("hu-fi-et", "Hungarian, Finnish, Estonian");
    map.insert("tg", "Tajik");
    map.insert("he", "Hebrew");
    map.insert("tk", "Turkmen");
    map.insert("hy-ka", "Armenian, Georgian");
    map.insert("tt-ba", "Tatar, Bashkir");
    map.insert("mn", "Mongolian");
    map.insert("be", "Belarusian");
    map.insert("lt-lv", "Lithuanian, Latvian");
    map.insert("silero_vad", "Silero VAD");
    map.insert("tinylid", "TinyLID (Language ID)");
    map.insert("tinypar", "TinyPar (Paragraph Splitter)");
    map
}

fn enrich_label_and_size(slug: &str, size_bytes: u64, readme_groups: &[ReadmeModelMeta]) -> (String, String) {
    let known = known_label_map();
    let mut label = known
        .get(slug)
        .map(|s| (*s).to_string())
        .unwrap_or_else(|| slug.replace('-', ", "));

    let mut size_label = if size_bytes > 0 {
        format!("{:.1} MB", bytes_to_mb(size_bytes))
    } else {
        "—".to_string()
    };

    if size_bytes == 0 || !known.contains_key(slug) {
        let slug_lower = slug.to_lowercase();
        for group in readme_groups {
            let joined = group.languages.join(", ");
            if joined.to_lowercase().contains(&slug_lower) {
                if !known.contains_key(slug) {
                    label = joined;
                }
                if size_bytes == 0 {
                    size_label = group.size_label.clone();
                }
                break;
            }
        }
    }

    (label, size_label)
}

fn build_remote_model(
    filename: String,
    size_bytes: u64,
    models_dir: &Path,
    readme_groups: &[ReadmeModelMeta],
    prefer_hf: bool,
) -> RemoteModelInfo {
    let target_filename = target_filename_for(&filename);
    let slug = slug_from_filename(&filename);
    let (label, size_label) = enrich_label_and_size(&slug, size_bytes, readme_groups);
    let hf_url = format!("{HF_DOWNLOAD_BASE}/{filename}");
    let gh_url = format!("{GH_DOWNLOAD_BASE}/{filename}");
    let (download_url, fallback_url) = if prefer_hf {
        (hf_url, gh_url)
    } else {
        (gh_url, hf_url)
    };
    let local_path = models_dir.join(&target_filename);
    let installed = local_path.exists();
    let local_sha256 = if installed {
        compute_file_sha256(&local_path)
    } else {
        None
    };

    RemoteModelInfo {
        slug,
        label,
        filename: filename.clone(),
        target_filename,
        size_label,
        size_bytes,
        download_url,
        fallback_url,
        installed,
        local_sha256,
        remote_sha256: None,
        update_available: false,
        kind: kind_from_filename(&filename),
    }
}

fn is_supported_remote_file(filename: &str) -> bool {
    let lower = filename.to_lowercase();
    lower.ends_with(".tzf.gz")
        || lower.ends_with(".tzf")
        || lower.ends_with(".onnx.gz")
        || lower.ends_with(".onnx")
        || lower.ends_with(".bin.gz")
        || lower.ends_with(".tpar.gz")
}

async fn fetch_from_huggingface(
    client: &reqwest::Client,
    models_dir: &Path,
) -> Result<Vec<RemoteModelInfo>, String> {
    let response = client
        .get(HF_TREE_API)
        .send()
        .await
        .map_err(|err| err.to_string())?;
    if !response.status().is_success() {
        return Err(format!("HTTP {}", response.status()));
    }
    let entries: Vec<HfEntry> = response.json().await.map_err(|err| err.to_string())?;
    let readme = client
        .get(HF_README_URL)
        .send()
        .await
        .ok()
        .filter(|res| res.status().is_success());
    let readme_text = match readme {
        Some(res) => res.text().await.unwrap_or_default(),
        None => String::new(),
    };
    let readme_groups = parse_readme_table(&readme_text);

    let mut models = Vec::new();
    for entry in entries {
        if entry.entry_type != "file" && !entry.entry_type.is_empty() {
            continue;
        }
        let filename = entry
            .path
            .rsplit('/')
            .next()
            .unwrap_or(&entry.path)
            .to_string();
        if !is_supported_remote_file(&filename) {
            continue;
        }
        models.push(build_remote_model(
            filename,
            entry.size,
            models_dir,
            &readme_groups,
            true,
        ));
    }
    models.sort_by(|a, b| a.slug.cmp(&b.slug));
    Ok(models)
}

async fn fetch_from_github(
    client: &reqwest::Client,
    models_dir: &Path,
) -> Result<Vec<RemoteModelInfo>, String> {
    let response = client
        .get(GH_TREE_API)
        .send()
        .await
        .map_err(|err| err.to_string())?;
    if !response.status().is_success() {
        return Err(format!("HTTP {}", response.status()));
    }
    let entries: Vec<GhEntry> = response.json().await.map_err(|err| err.to_string())?;
    let readme = client
        .get(GH_README_URL)
        .send()
        .await
        .ok()
        .filter(|res| res.status().is_success());
    let readme_text = match readme {
        Some(res) => res.text().await.unwrap_or_default(),
        None => String::new(),
    };
    let readme_groups = parse_readme_table(&readme_text);

    let mut models = Vec::new();
    for entry in entries {
        if entry.entry_type != "file" && !entry.entry_type.is_empty() {
            continue;
        }
        if !is_supported_remote_file(&entry.name) {
            continue;
        }
        models.push(build_remote_model(
            entry.name,
            entry.size,
            models_dir,
            &readme_groups,
            false,
        ));
    }
    models.sort_by(|a, b| a.slug.cmp(&b.slug));
    Ok(models)
}

pub async fn fetch_remote_catalog(use_system_proxy: bool) -> RemoteCatalogResult {
    let models_dir = config::models_dir();
    let client = match build_http_client(use_system_proxy) {
        Ok(c) => c,
        Err(err) => {
            return RemoteCatalogResult {
                source: "offline".to_string(),
                models: Vec::new(),
                error: Some(err),
            };
        }
    };

    if let Ok(models) = fetch_from_huggingface(&client, &models_dir).await {
        if !models.is_empty() {
            return RemoteCatalogResult {
                source: "huggingface".to_string(),
                models,
                error: None,
            };
        }
    }

    match fetch_from_github(&client, &models_dir).await {
        Ok(models) => RemoteCatalogResult {
            source: "github".to_string(),
            models,
            error: None,
        },
        Err(err) => RemoteCatalogResult {
            source: "offline".to_string(),
            models: Vec::new(),
            error: Some(err),
        },
    }
}

fn decompress_gz_bytes(bytes: &[u8]) -> io::Result<Vec<u8>> {
    let mut decoder = GzDecoder::new(bytes);
    let mut out = Vec::new();
    decoder.read_to_end(&mut out)?;
    Ok(out)
}

fn decompress_gz_file(src: &Path, dst: &Path) -> io::Result<()> {
    let input = File::open(src)?;
    let mut decoder = GzDecoder::new(input);
    let temp_dst = dst.with_extension("extract.tmp");
    let mut output = File::create(&temp_dst)?;
    io::copy(&mut decoder, &mut output)?;
    output.flush()?;
    drop(output);
    if dst.exists() {
        fs::remove_file(dst)?;
    }
    fs::rename(&temp_dst, dst)?;
    Ok(())
}

async fn stream_to_file(
    app: &AppHandle,
    client: &reqwest::Client,
    url: &str,
    filename: &str,
    dest_path: &Path,
) -> Result<(), String> {
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|err| err.to_string())?;
    if !response.status().is_success() {
        return Err(format!("HTTP {}", response.status()));
    }

    let total_bytes = response.content_length().unwrap_or(0);
    let mut file = File::create(dest_path).map_err(|err| err.to_string())?;
    let mut stream = response.bytes_stream();
    let mut downloaded_bytes = 0u64;

    while let Some(chunk_result) = stream.next().await {
        let chunk = chunk_result.map_err(|err| err.to_string())?;
        file.write_all(&chunk).map_err(|err| err.to_string())?;
        downloaded_bytes = downloaded_bytes.saturating_add(chunk.len() as u64);
        let percent = if total_bytes > 0 {
            ((downloaded_bytes as f64 / total_bytes as f64) * 100.0).min(100.0)
        } else {
            0.0
        };
        let _ = app.emit(
            DOWNLOAD_PROGRESS_EVENT,
            DownloadProgress {
                filename: filename.to_string(),
                downloaded_bytes,
                total_bytes,
                percent,
                stage: "downloading".to_string(),
            },
        );
    }

    file.flush().map_err(|err| err.to_string())?;
    Ok(())
}

pub async fn download_model_file(
    app: &AppHandle,
    filename: String,
    download_url: String,
    fallback_url: String,
    use_system_proxy: bool,
) -> Result<String, String> {
    let models_dir = config::models_dir();
    fs::create_dir_all(&models_dir).map_err(|err| err.to_string())?;
    let client = build_http_client(use_system_proxy)?;

    let temp_download = models_dir.join(format!("{filename}.part"));
    let first_attempt = stream_to_file(app, &client, &download_url, &filename, &temp_download).await;
    if first_attempt.is_err() {
        let _ = fs::remove_file(&temp_download);
        stream_to_file(app, &client, &fallback_url, &filename, &temp_download).await?;
    }

    let target_name = target_filename_for(&filename);
    let final_path = models_dir.join(&target_name);
    let staged_path = models_dir.join(format!("{target_name}.tmp"));
    let kind_str = match kind_from_filename(&filename) {
        ModelKind::Vad => "vad",
        ModelKind::Language => "asr",
    };

    if filename.to_lowercase().ends_with(".gz") {
        let _ = app.emit(
            DOWNLOAD_PROGRESS_EVENT,
            DownloadProgress {
                filename: filename.clone(),
                downloaded_bytes: 0,
                total_bytes: 0,
                percent: 100.0,
                stage: "extracting".to_string(),
            },
        );
        let src_clone = temp_download.clone();
        let dst_clone = staged_path.clone();
        let extract_res =
            tokio::task::spawn_blocking(move || decompress_gz_file(&src_clone, &dst_clone))
                .await
                .map_err(|err| err.to_string())?;
        let _ = fs::remove_file(&temp_download);
        if let Err(err) = extract_res {
            let _ = fs::remove_file(&staged_path);
            return Err(err.to_string());
        }
    } else if let Err(err) = fs::rename(&temp_download, &staged_path) {
        let _ = fs::remove_file(&temp_download);
        return Err(err.to_string());
    }

    let validate_path = staged_path.clone();
    let app_clone = app.clone();
    let validate_res = tokio::task::spawn_blocking(move || {
        model_validator::validate_model_isolated(&validate_path, kind_str, Some(&app_clone))
    })
    .await
    .map_err(|err| err.to_string())?;

    if let Err(err) = validate_res {
        let _ = fs::remove_file(&staged_path);
        return Err(err);
    }

    atomic_replace_file(&staged_path, &final_path).map_err(|err| {
        let _ = fs::remove_file(&staged_path);
        err.to_string()
    })?;

    let _ = app.emit(
        DOWNLOAD_PROGRESS_EVENT,
        DownloadProgress {
            filename,
            downloaded_bytes: 0,
            total_bytes: 0,
            percent: 100.0,
            stage: "done".to_string(),
        },
    );

    Ok(target_name)
}

pub fn atomic_replace_file(staged: &Path, target: &Path) -> io::Result<()> {
    if target.exists() {
        fs::remove_file(target)?;
    }
    fs::rename(staged, target)?;
    Ok(())
}

pub fn normalize_manual_target_filename(slug: &str, original_filename: &str) -> Result<String, String> {
    let lower = original_filename.to_lowercase();
    if !(lower.ends_with(".gz") || lower.ends_with(".tzf") || lower.ends_with(".onnx")) {
        return Err("Only .gz, .tzf, or .onnx files are supported.".to_string());
    }
    let clean_slug: String = slug
        .trim()
        .to_lowercase()
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '-' || *ch == '_')
        .collect();
    if clean_slug.is_empty() {
        return Err("Slug must contain letters or numbers.".to_string());
    }
    let base_original = target_filename_for(original_filename);
    if base_original.to_lowercase().ends_with(".onnx") {
        Ok(format!("{clean_slug}.onnx"))
    } else {
        Ok(format!("{clean_slug}.tzf"))
    }
}

pub fn save_manual_model(
    slug: &str,
    original_filename: &str,
    bytes: &[u8],
    app_handle: Option<&AppHandle>,
) -> Result<String, String> {
    let models_dir = config::models_dir();
    fs::create_dir_all(&models_dir).map_err(|err| err.to_string())?;
    let target_name = normalize_manual_target_filename(slug, original_filename)?;
    let final_path = models_dir.join(&target_name);
    let temp_path = models_dir.join(format!("{target_name}.tmp"));
    let kind_str = if target_name.to_lowercase().ends_with(".onnx") {
        "vad"
    } else {
        "asr"
    };

    let payload = if original_filename.to_lowercase().ends_with(".gz") {
        decompress_gz_bytes(bytes).map_err(|err| format!("Failed to decompress .gz file: {err}"))?
    } else {
        bytes.to_vec()
    };

    fs::write(&temp_path, payload).map_err(|err| err.to_string())?;
    if let Err(err) = model_validator::validate_model_isolated(&temp_path, kind_str, app_handle) {
        let _ = fs::remove_file(&temp_path);
        return Err(err);
    }
    atomic_replace_file(&temp_path, &final_path).map_err(|err| {
        let _ = fs::remove_file(&temp_path);
        err.to_string()
    })?;
    Ok(target_name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::write::GzEncoder;
    use flate2::Compression;

    #[test]
    fn parses_readme_table_rows() {
        let sample = r#"
        <table>
          <tbody>
            <tr><td rowspan="2" align="right">31.9 MiB</td><td>English</td></tr>
            <tr><td>Russian</td></tr>
            <tr><td align="right">34.2 MiB</td><td>Persian</td></tr>
          </tbody>
        </table>
        "#;
        let groups = parse_readme_table(sample);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].size_label, "31.9 MiB");
        assert_eq!(groups[0].languages, vec!["English", "Russian"]);
        assert_eq!(groups[1].size_label, "34.2 MiB");
        assert_eq!(groups[1].languages, vec!["Persian"]);
    }

    #[test]
    fn normalizes_manual_filenames() {
        assert_eq!(
            normalize_manual_target_filename("FA", "fa.tzf.gz").unwrap(),
            "fa.tzf"
        );
        assert_eq!(
            normalize_manual_target_filename("silero_vad", "silero_vad.onnx.gz").unwrap(),
            "silero_vad.onnx"
        );
        assert!(normalize_manual_target_filename("fa", "notes.txt").is_err());
    }

    #[test]
    fn decompresses_gzip_payload() {
        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(b"tinyasr-model-bytes").unwrap();
        let compressed = encoder.finish().unwrap();
        let decoded = decompress_gz_bytes(&compressed).unwrap();
        assert_eq!(decoded, b"tinyasr-model-bytes");
    }

    #[test]
    fn atomic_replace_overwrites_safely() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_dir = std::env::temp_dir().join(format!("nava_atomic_test_{stamp}"));
        fs::create_dir_all(&temp_dir).unwrap();
        let target = temp_dir.join("model.tzf");
        let staged = temp_dir.join("model.tzf.tmp");
        fs::write(&target, b"old-valid").unwrap();
        fs::write(&staged, b"new-valid").unwrap();
        atomic_replace_file(&staged, &target).unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"new-valid");
        assert!(!staged.exists());
        let _ = fs::remove_dir_all(temp_dir);
    }
}
