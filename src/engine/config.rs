use serde::{Serialize, Deserialize};
use std::io;
use std::path::Path;
use std::fs::OpenOptions;
use std::sync::Arc;
use crate::engine::builders::Builder;
use crate::engine::matchers::Matcher;


#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    pub rule_name : String,
    pub matcher : Matcher,
    pub builder : Builder
}

impl Rule {
    pub fn new(rule_name : &str, matcher : Matcher, builder : Builder) -> Rule {
        Rule { rule_name : rule_name.to_string(), matcher, builder }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "camelCase")]
pub struct ConfigData {
    pub ignores : Vec<String>,
    pub rules: Vec<Rule>
}

impl Default for ConfigData {
    fn default() -> Self {
        Self::new()
    }
}

impl ConfigData {
    pub fn new() -> ConfigData {
        ConfigData {
            ignores : vec!(),
            rules : vec!()
        }
    }

    pub fn from_file(path: &Path) -> Result<ConfigData, ConfigError> {
        let file_result = OpenOptions::new()
            .read(true)
            .open(path);
        match file_result {            
            Err(e) => {
                log::error!("Failed to open config file : '{}' ({})", path.display(), e);
                Err(ConfigError::ReadFile)
            },
            Ok(f) => {
                match serde_json::from_reader::<std::fs::File, ConfigData>(f) {
                    Err(e) => {
                        log::error!("Failed to read config file : '{}' ({})", path.display(), e);
                        Err(ConfigError::ParseJson)
                    },
                    Ok(data) => {
                        Ok(data)
                    }
                }
            }
        }
    }

    pub fn save_to_file(&self, path : &Path) -> Result<(), io::Error>{
        let file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(path)?;
        serde_json::to_writer_pretty(file, &self)?;
        Ok(())
    }
}

pub struct Config {
    pub ignores : Vec<glob::Pattern>,
    pub rules: Vec<Arc<Rule>>
}

#[derive(Debug)]
pub enum ConfigError {
    ReadFile,
    ParseJson,
    BadIgnorePattern
}

impl Config {
    pub fn from_data(data: ConfigData) -> Result<Config, ConfigError> {
        let mut ignores = Vec::<glob::Pattern>::new();
        for ignore_str in data.ignores {
            match glob::Pattern::new(&ignore_str) {
                Ok(pattern) => { ignores.push(pattern); },
                Err(e) => {
                    log::error!("Bad ignore patter : '{}' ({})", ignore_str, e);
                    return Err(ConfigError::BadIgnorePattern);
                }
            }
        }                        
        Ok(Config {
            rules: data.rules.into_iter().map(Arc::new).collect(),
            ignores
        })
}

    pub fn from_file(path: &Path) -> Result<Config, ConfigError> {
        match ConfigData::from_file(path) {
            Ok(data) => {
                Config::from_data(data)
            },
            Err(e) => {
                log::error!("Failed to open config file : '{}' ({:?})", path.display(), e);
                Err(ConfigError::ReadFile)
            }
        }
    }

    pub fn is_file_ignored(&self, file_path: &Path) -> bool {
        self.ignores.iter().any(|i| { i.matches_path(file_path) })
    }

    pub fn find_matching_rule(&self, file_path: &Path) -> Option<&Arc<Rule>> {
        self.rules.iter().find(|rule| { rule.matcher.does_file_match(file_path)})
    }
}
