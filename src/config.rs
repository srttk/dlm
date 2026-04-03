use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Clone)]
pub struct Config {
    pub video: Vec<String>,
    pub blocked: Vec<String>,
    pub ignore_url_query_params: Vec<String>,
}

impl Config {
    pub fn load() -> Self {
        let mut config = Config::default();

        // 1. Load global config
        if let Some(home) = dirs::home_dir() {
            let global_path = home.join(".dlmrc.toml");
            config.merge_from_file(&global_path);
        }

        // 2. Load local config
        let local_path = PathBuf::from("dlmrc.toml");
        config.merge_from_file(&local_path);

        config
    }

    fn merge_from_file(&mut self, path: &Path) {
        if let Ok(content) = fs::read_to_string(path) {
            let mut current_section = String::new();
            for line in content.lines() {
                // Ignore comments starting with // or #
                let line = line.split("//").next().unwrap_or("").trim();
                let line = line.split('#').next().unwrap_or("").trim();
                if line.is_empty() {
                    continue;
                }
                if line.starts_with('[') && line.ends_with(']') {
                    current_section = line[1..line.len() - 1].to_string();
                } else {
                    let val = line.to_string();
                    match current_section.as_str() {
                        "video" => {
                            if !self.video.contains(&val) {
                                self.video.push(val);
                            }
                        }
                        "blocked" => {
                            if !self.blocked.contains(&val) {
                                self.blocked.push(val);
                            }
                        }
                        "ignore_url_query_params" => {
                            if !self.ignore_url_query_params.contains(&val) {
                                self.ignore_url_query_params.push(val);
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    pub fn maybe_create_global_default() {
        if let Some(home) = dirs::home_dir() {
            let global_path = home.join(".dlmrc.toml");
            if !global_path.exists() {
                let default_content = r#"[video] // use yt-dlp tool for this sites
youtube.com
dailymotion.com
facebook.com
x.com
instagram.com

[blocked] // block downloading from these sites
somebadsite.com

[ignore_url_query_params] 
ssid
pid
utm_source
list
fbclid
pp
t
"#;
                let _ = fs::write(global_path, default_content);
            }
        }
    }
}
