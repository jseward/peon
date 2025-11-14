use serde::{Serialize, Deserialize};
use std::hash::Hash;
use std::path::Path;
use std::fs::OpenOptions;

use super::TextureType;

pub const MESH_MATERIAL_FILE_EXTENSION : &str = "mesh_material";

#[derive(Serialize, Deserialize, Hash)]
pub struct MeshMaterial {
    pub base_color_texture : Option<String>,
    pub occlusion_roughness_metallic_texture : Option<String>,
    pub normal_texture : Option<String>,
    pub mask_texture : Option<String>
}

pub struct MeshMaterialFromFileError;

impl MeshMaterial {
    pub fn from_file(path : &Path) -> Result<MeshMaterial, MeshMaterialFromFileError> {
        let file_result = OpenOptions::new()
            .read(true)
            .open(path);
        match file_result {            
            Err(e) => {
                log::error!("Failed to open mesh material file : '{}' ({})", path.display(), e);
                Err(MeshMaterialFromFileError)
            },
            Ok(f) => {
                match serde_json::from_reader::<std::fs::File, MeshMaterial>(f) {
                    Ok(mesh_material) => {
                        Ok(mesh_material)
                    }
                    Err(e) => {
                        log::error!("Failed to read mesh material : '{}' ({})", path.display(), e);
                        Err(MeshMaterialFromFileError)
                    }
                }
            }
        }
    }

    pub fn base_color_texture_type() -> TextureType {
        TextureType::from("MeshColor")
    }

    pub fn occlusion_roughness_metallic_texture_type() -> TextureType {
        TextureType::from("MeshOrm")
    }

    pub fn normal_texture_type() -> TextureType {
        TextureType::from("MeshNormal")
    }

    pub fn mask_texture_type() -> TextureType {
        TextureType::from("MeshMask")
    }
}
