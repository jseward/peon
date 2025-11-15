use std::fmt;
use serde::{Serialize, Deserialize};
use core::str;
use std::{fs, io::Write, path::{Path, PathBuf}};
use std::hash::{DefaultHasher, Hash, Hasher};
use jsonschema::{Validator};
use blake2::{Blake2s256, Digest};
use file_hashing::get_hash_file;

use super::{BuildFile, BuildFileContext, BuildFileOutput, BuilderParams};

#[derive(Debug)]
pub enum GetValidatorError {
    NoSchemaFileConfigured,
    NoSchemaFolderPathConfigured,
    SchemaFileReadError(PathBuf, std::io::Error),
    SchemaFileParseError(serde_json::Error),
    CreateValidatorError(String)
}

impl fmt::Display for GetValidatorError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            GetValidatorError::NoSchemaFileConfigured => write!(f, "NoSchemaFileConfigured"),
            GetValidatorError::NoSchemaFolderPathConfigured => write!(f, "NoSchemaFolderPathConfigured. use --json-schema-folder-path"),
            GetValidatorError::SchemaFileReadError(p, e) => write!(f, "SchemaFileReadError '{}': {}", p.display(), e.to_string()),
            GetValidatorError::SchemaFileParseError(e) => write!(f, "SchemaFileParseError : {}", e.to_string()),
            GetValidatorError::CreateValidatorError(e) => write!(f, "CreateValidatorError : {}", e.to_string()),
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "camelCase")]
pub struct CopyJsonFileBuilder {
    destination_folder : String,
    schema_file_name : Option<String>,

    #[serde(skip)]
    schema_validator : lazy_init::Lazy<Result<Validator, GetValidatorError>>,    
}

fn get_schema_file_path(schema_folder_path : &PathBuf, schema_file_name : &String) -> PathBuf {
    PathBuf::from_iter([schema_folder_path, &PathBuf::from(schema_file_name)])
}

impl CopyJsonFileBuilder {
    pub fn get_schema_validator(&self, schema_folder_path : &Option<PathBuf>) -> &Result<Validator, GetValidatorError> {
        self.schema_validator.get_or_create(|| {
            if self.schema_file_name.is_none() {
                return Err(GetValidatorError::NoSchemaFileConfigured)
            }
            
            if schema_folder_path.is_none() {
                return Err(GetValidatorError::NoSchemaFolderPathConfigured)
            }

            let schema_file_path = get_schema_file_path(schema_folder_path.as_ref().unwrap(), self.schema_file_name.as_ref().unwrap());
            log::debug!("Lazily creating JsonSchema Validator for {}...", schema_file_path.display());
            
            match fs::read(&schema_file_path) {
                Ok(json_data) => {
                    match serde_json::from_slice::<serde_json::Value>(&json_data) {
                        Ok(json) => {
                            match Validator::new(&json) {
                                Ok(validator) => {
                                    return Ok(validator);
                                },
                                Err(e) => {
                                    return Err(GetValidatorError::CreateValidatorError(e.to_string()));
                                }
                            }
                        },
                        Err(e) => {
                            return Err(GetValidatorError::SchemaFileParseError(e))
                        }
                    }
                },
                Err(e) => {
                    return Err(GetValidatorError::SchemaFileReadError(schema_file_path.clone(), e))
                }
            }
        })
    }
}

impl BuildFile for CopyJsonFileBuilder {
    fn get_builder_hash(&self, builder_params : &BuilderParams) -> u64 {
        let mut s = DefaultHasher::new();
        self.destination_folder.hash(&mut s);
        if let Some(name) = &self.schema_file_name {
            name.hash(&mut s);
            
            let schema_file_path = get_schema_file_path(builder_params.json_schema_folder_path.as_ref().unwrap(), self.schema_file_name.as_ref().unwrap());
            let mut file_hash = Blake2s256::new();
            match get_hash_file(&schema_file_path, &mut file_hash) {
                Ok(hash_result) => {
                    hash_result.hash(&mut s);
                },
                Err(e) => {
                    log::error!("Failed to hash schema file '{}': {}", schema_file_path.display(), e.to_string());
                }
            }
        }
        builder_params.json_schema_folder_path.hash(&mut s);
        s.finish()
    }

    fn get_destination_folder_name(&self) -> &str {
        return self.destination_folder.as_str();
    }

    fn make_destination_file_path(&self, destination_root_folder_path: &Path, source_file_path: &Path) -> PathBuf {
        super::make_destination_file_path_for_file(destination_root_folder_path, &self.destination_folder, None, source_file_path)
    }

    fn will_bundle_files(&self) -> bool {
        false
    }

    fn build_file(&self, params: &BuilderParams, context : BuildFileContext) -> anyhow::Result<BuildFileOutput> {
        let json_data = fs::read(context.source_file_path.as_path())?; 

        // TODO : serde gracefully handles duplicate keys internally. wait for PR to be merged
        // https://github.com/serde-rs/json/pull/1113

        let json = serde_json::from_slice::<serde_json::Value>(&json_data)?;

        if self.schema_file_name.is_some() {
            match self.get_schema_validator(&params.json_schema_folder_path) {
                Ok(validator) => {
                if let Err(validation_error) = validator.validate(&json) {
                        // this is a bit crufty not returning the actual error but a string but can't get
                        // it to work with lifetime of &json...
                        return Err(anyhow::anyhow!(validation_error.to_string()));
                    }
                    log::debug!("json schema validation passed for '{}'", context.source_file_path.display()); 
                }
                Err(get_validator_err) => {
                return Err(anyhow::anyhow!(get_validator_err.to_string()));
                }
            }
        }
        else  {
            log::debug!("json schema file not configured for '{}'", context.source_file_path.display()); 
        }

        let mut file = fs::OpenOptions::new()
                        .create(true)
                        .truncate(true)
                        .write(true)
                        .open(context.destination_file_path.as_path())?;

        file.write_all(&json_data)?;

        Ok(BuildFileOutput::new(context))
    }
}
