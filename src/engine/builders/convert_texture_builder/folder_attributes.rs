use std::fmt;
use std::fs::OpenOptions;
use std::str::FromStr;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::thread;
use super::{TextureType, TextureTypeSet};
use super::mesh_material::{MeshMaterial, MESH_MATERIAL_FILE_EXTENSION};

// Defines the TextureType for texture files within the scope of a file folder.
// Combine FolderMetadata AND other sources of TextureType mappings (ex. MeshMaterial)
#[derive(Default)]
pub struct FolderAttributes {
    name_map : HashMap<String, Arc<TextureType>>,
    postfix_map : HashMap<String, Arc<TextureType>>,
    extension_map : HashMap<String, Arc<TextureType>>,
    wildcard : Option<Arc<TextureType>>
}

impl FolderAttributes {
    #[cfg(test)]
    fn from_name(name : &str, texture_type: &str) -> FolderAttributes {
        let mut attributes = FolderAttributes::default();
        attributes.name_map.insert(name.to_string(), Arc::new(texture_type.to_string().clone()));
        attributes
    }

    #[cfg(test)]
    fn from_extension(extension : &str, texture_type: &str) -> FolderAttributes {
        let mut attributes = FolderAttributes::default();
        attributes.extension_map.insert(extension.to_string(), Arc::new(texture_type.to_string().clone()));
        attributes
    }

    #[cfg(test)]
    fn from_postfix(postfix : &str, texture_type: &str) -> FolderAttributes {
        let mut attributes = FolderAttributes::default();
        attributes.postfix_map.insert(postfix.to_string(), Arc::new(texture_type.to_string().clone()));
        attributes
    }
}

#[derive(PartialEq, Debug)]
enum FolderPattern {
    Name(String),
    Postfix(String),
    Extension(String),
    Wildcard
}

#[derive(PartialEq, Debug)]
enum ParseFolderPatternError {
    NameHasExtension
}

impl FromStr for FolderPattern {
    type Err = ParseFolderPatternError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.strip_prefix("*") {
            Some(wildcard_s) => {
                if wildcard_s.is_empty() {
                    return Ok(FolderPattern::Wildcard);
                }

                match wildcard_s.strip_prefix(".") {
                    Some(extension_s) => {
                        Ok(FolderPattern::Extension(extension_s.to_string()))
                    }
                    None => {
                        Ok(FolderPattern::Postfix(wildcard_s.to_string()))
                    }
                }
            }
            None => {
                if s.contains(".") {
                    return Err(ParseFolderPatternError::NameHasExtension);
                }

                Ok(FolderPattern::Name(s.to_string()))
            }
        }
    }    
}

#[derive(Debug)]
enum AddPatternError {
    UnknownTextureType(String),
    FailedToParsePattern(String, ParseFolderPatternError),
    DuplicateWildcard
}

impl fmt::Display for AddPatternError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::UnknownTextureType(texture_type) => write!(f, "UnknownTextureType({})", texture_type),
            Self::FailedToParsePattern(pattern, err) => write!(f, "FailedToParsePattern:{:?}({})", err, pattern),
            Self::DuplicateWildcard => write!(f, "DuplicateWildcard"),
        }
    }
}

impl FolderAttributes {
    const METADATA_FILE_NAME : &str = ".texconv";

    pub fn new(folder_path: &Path, texture_types: &TextureTypeSet) -> FolderAttributes {
        let mut attr = FolderAttributes::default();
        attr.fill_from_metadata(texture_types, folder_path);
        attr.fill_from_mesh_materials(texture_types, folder_path);
        attr
    }

    fn fill_from_metadata(&mut self, texture_types: &TextureTypeSet, folder_path: &Path) {
        let mut metadata_path = folder_path.to_path_buf();
        metadata_path.push(Self::METADATA_FILE_NAME);
        if metadata_path.is_file() {
            log::debug!("{:?}, Reading '{}' for texture folder metadata...", thread::current().id(), metadata_path.display());
            let file_result = OpenOptions::new()
                .read(true)
                .open(metadata_path.as_path());
            match file_result {            
                Err(e) => {
                    log::error!("Failed to open convert texture metadata file : '{}' ({})", metadata_path.display(), e);
                },
                Ok(f) => {
                    match serde_json::from_reader::<std::fs::File, HashMap<String, TextureType>>(f) {
                        Ok(metadata) => {                        
                            for (pattern, texture_type) in metadata.iter() {
                                self.add_pattern(texture_types, pattern, texture_type.clone()).unwrap_or_else(|e| {
                                    log::error!("Failed to add pattern ({}) found in '{}' : {}", pattern, metadata_path.display(), e);
                                });
                            }
                        }
                        Err(e) => {
                            log::error!("Failed to read file : '{}' ({})", metadata_path.display(), e);
                        }
                    }
                }
            }
        }
    }

    fn fill_from_mesh_materials(&mut self, texture_types: &TextureTypeSet, folder_path: &Path) {
        for entry in folder_path.read_dir().unwrap() {
            let file_path = &entry.unwrap().path();
            if let Some(extension) = file_path.extension() {
                if extension.to_string_lossy() == MESH_MATERIAL_FILE_EXTENSION {
                    log::debug!("Reading '{}' for mesh material texture metadata...", file_path.display());
                    if let Ok(mesh_material) = MeshMaterial::from_file(file_path) {
                        
                        let mut add_pattern_helper = |pattern : &Option<String>, texture_type : TextureType| {
                            if let Some(pattern) = pattern {
                                let name = match pattern.split_once('.') {
                                    Some((name, _ext)) => name,
                                    None => pattern
                                };
                                self.add_pattern(texture_types, name, texture_type.clone()).unwrap_or_else(|e| {
                                    log::error!("Failed to add pattern ({}) found in '{}' : {} ({})", pattern, file_path.display(), e, texture_type);
                                });
                            }
                        };

                        add_pattern_helper(&mesh_material.base_color_texture, MeshMaterial::base_color_texture_type());
                        add_pattern_helper(&mesh_material.occlusion_roughness_metallic_texture, MeshMaterial::occlusion_roughness_metallic_texture_type());
                        add_pattern_helper(&mesh_material.normal_texture, MeshMaterial::normal_texture_type());
                        add_pattern_helper(&mesh_material.mask_texture, MeshMaterial::mask_texture_type());
                    }
                }
            }
        }
    }

    fn add_pattern(&mut self, texture_types: &TextureTypeSet, pattern: &str, texture_type: TextureType) -> Result<(), AddPatternError> {
        if !texture_types.contains(&texture_type) {
            return Err(AddPatternError::UnknownTextureType(texture_type));
        }

        match FolderPattern::from_str(pattern) {
            Ok(p) => {
                match p {
                    FolderPattern::Name(name) => {
                        self.name_map.insert(name, Arc::new(texture_type));
                    },
                    FolderPattern::Postfix(postfix) => {
                        self.postfix_map.insert(postfix, Arc::new(texture_type));
                    }
                    FolderPattern::Extension(extension) => {
                        self.extension_map.insert(extension, Arc::new(texture_type));
                    }
                    FolderPattern::Wildcard => {
                        if self.wildcard.is_some() {
                            return Err(AddPatternError::DuplicateWildcard);
                        }
                        else {
                            self.wildcard = Some(Arc::new(texture_type));
                        }                                
                    }
                }
            }
            Err(e) => {
                return Err(AddPatternError::FailedToParsePattern(pattern.to_string(), e));
            }
        }

        Ok(())
    }

    pub fn resolve_texture_type(self : &FolderAttributes, path: &Path) -> Option<Arc<TextureType>> {
        if let Some(extension) = path.extension() {
            if let Some(texture_type) = self.extension_map.get(extension.to_str().unwrap()) {
                return Some(texture_type.clone());
            }
        }

        if let Some(file_stem) = path.file_stem() {
            if let Some(file_stem_str) = file_stem.to_str() {

                // Error(NameHasExtension) - ignoring extension for names because most data files (ex. mesh materials) do not specify the extension explicitely.
                if let Some(texture_type) = self.name_map.get(file_stem_str) {
                    return Some(texture_type.clone());
                }
    
                match self.postfix_map.keys().find(|k| file_stem_str.ends_with(k.as_str())) {
                    None => {},
                    Some(key) => {
                        return Some(self.postfix_map.get(key).unwrap().clone());
                    }
                }
            }
        }
        
        if let Some(wildcard) = &self.wildcard {
            return Some(wildcard.clone());
        }

        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_folder_pattern() {
        assert_eq!(FolderPattern::from_str("*"), Ok(FolderPattern::Wildcard));
        assert_eq!(FolderPattern::from_str("*.json"), Ok(FolderPattern::Extension("json".to_string())));
        assert_eq!(FolderPattern::from_str("*_foo"), Ok(FolderPattern::Postfix("_foo".to_string())));
        assert_eq!(FolderPattern::from_str("foo"), Ok(FolderPattern::Name("foo".to_string())));
    }

    #[test]
    fn resolve_texture_type_from_name() {
        assert_eq!(FolderAttributes::from_name("foo", "TEST").resolve_texture_type(Path::new("a/b/foo.bar")), Some(Arc::new("TEST".to_string())));
        assert_eq!(FolderAttributes::from_name("foo", "TEST").resolve_texture_type(Path::new("a/b/foo2.bar")), None);
    }

    #[test]
    fn resolve_texture_type_from_extension() {
        assert_eq!(FolderAttributes::from_extension("bar", "TEST").resolve_texture_type(Path::new("a/b/foo.bar")), Some(Arc::new("TEST".to_string())));
        assert_eq!(FolderAttributes::from_extension("bar", "TEST").resolve_texture_type(Path::new("a/b/foo.bar2")), None);
    }

    #[test]
    fn resolve_texture_type_from_postfix() {
        assert_eq!(FolderAttributes::from_postfix("bar", "TEST").resolve_texture_type(Path::new("a/b/foo_bar.json")), Some(Arc::new("TEST".to_string())));
        assert_eq!(FolderAttributes::from_postfix("bar", "TEST").resolve_texture_type(Path::new("a/b/foo_bar2.json")), None);
    }
}
