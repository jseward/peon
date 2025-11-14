use serde::{Serialize, Deserialize};
use core::str;
use std::{fs, io::Write, path::{Path, PathBuf}};
use std::hash::{DefaultHasher, Hash, Hasher};
use jsonschema::Validator;

use super::{BuildFile, BuildFileContext, BuildFileOutput, BuilderParams};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "camelCase")]
pub struct CopyJsonFileBuilder {
    destination_folder : String,
    schema_file_name : Option<String>,

    #[serde(skip)]
    schema_validator : lazy_init::Lazy<Option<Validator>>,    
}

impl Hash for CopyJsonFileBuilder {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.destination_folder.hash(h);
        if let Some(name) = &self.schema_file_name {
            name.hash(h);
        }

        // ignore texture_type_data
    }    
}

impl CopyJsonFileBuilder {
    pub fn get_schema_validator(&self, schema_folder_path : &Option<PathBuf>) -> &Option<Validator> {
        self.schema_validator.get_or_create(|| {
            if let Some(schema_file_name) = &self.schema_file_name {
                if let Some(schema_folder_path) = schema_folder_path {
                    log::debug!("Lazily creating JsonSchema Validator for {}...", schema_file_name);
                    let mut schema_file_path = schema_folder_path.clone();
                    schema_file_path.push(schema_file_name);
                    match fs::read(&schema_file_path) {
                        Ok(json_data) => {
                            match serde_json::from_slice::<serde_json::Value>(&json_data) {
                                Ok(json) => {
                                    match Validator::new(&json) {
                                        Ok(validator) => {
                                            return Some(validator);
                                        },
                                        Err(e) => {
                                            log::error!("Error creating json schema validator with '{}' : {:?}", schema_file_path.display(), e);
                                        }
                                    }
                                },
                                Err(e) => {
                                    log::error!("Error parsing json schema '{}' : {:?}", schema_file_path.display(), e);
                                }
                    }
                        },
                        Err(e) => {
                            log::error!("Error reading json schema file '{}' : {:?}", schema_file_path.display(), e);
                        }
                    }
                }
                else {
                    log::error!("No json_schema_path provided.");
                }
            }
            None
        })
    }
}

impl BuildFile for CopyJsonFileBuilder {
    fn get_builder_hash(&self, builder_params : &BuilderParams) -> u64 {
        let mut s = DefaultHasher::new();
        self.hash(&mut s);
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
        if let Some(validator) = self.get_schema_validator(&params.json_schema_folder_path) {
            if let Err(validation_error) = validator.validate(&json) {
                // this is a bit crufty not returning the actual error but a string but can't get
                // it to work with lifetime of &json...
                return Err(anyhow::anyhow!(validation_error.to_string()));
            }
            log::debug!("json schema validation passed for '{}'", context.source_file_path.display());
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
