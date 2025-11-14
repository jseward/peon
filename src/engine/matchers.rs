use serde::{Serialize, Deserialize};
use std::path::Path;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "camelCase")]
#[serde(rename_all_fields = "camelCase")]
#[serde(tag = "type")]
pub enum Matcher {
    FileExtension{ 
        file_extensions: Vec<String> 
    },
    FileName{ 
        file_names: Vec<String> 
    },
    FolderName{ 
        folder_name: String 
    }
}

impl Matcher {
    pub fn does_file_match(self : &Matcher, file_path : &Path) -> bool {
        match self {

            Matcher::FileExtension { file_extensions } => {
                let ext = file_path.extension();
                if ext.is_some() {
                    let ext_str = ext.unwrap().to_str().unwrap_or("");
                    return file_extensions.iter().any(|match_ext| match_ext == ext_str);
                }
                false
            },

            Matcher::FileName { file_names } => {
                if let Some(name) = file_path.file_name() {
                    return file_names.iter().any(|match_name| match_name == name.to_str().unwrap_or(""));
                }
                false
            },

            Matcher::FolderName { folder_name } => {
                let num_parts = file_path.iter().count();
                if num_parts > 1 {
                    return file_path.iter().take(num_parts - 1).any(|part| part.to_str().unwrap_or("") == folder_name );
                }
                false
            },
        }
    }

    #[cfg(test)]
    fn from_file_extension(file_extensions : Vec<&str>) -> Matcher {
        Matcher::FileExtension { file_extensions:file_extensions.iter().map(|n| n.to_string()).collect() }
    }

    #[cfg(test)]
    fn from_file_name(file_names : Vec<&str>) -> Matcher {
        Matcher::FileName { file_names:file_names.iter().map(|n| n.to_string()).collect() }
    }

    #[cfg(test)]
    fn from_folder_name(folder_name : &str) -> Matcher {
        Matcher::FolderName { folder_name:folder_name.to_string() }
    }    
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_file_extension() {
        assert_eq!(Matcher::from_file_extension(["txt", "json"].to_vec()).does_file_match(Path::new("a/b/c/foo.txt")), true);
        assert_eq!(Matcher::from_file_extension(["txt", "json"].to_vec()).does_file_match(Path::new("a/b/c/bar.json")), true);
        assert_eq!(Matcher::from_file_extension(["txt", "json"].to_vec()).does_file_match(Path::new("a/b/c/bar.txt2")), false);
    }

    #[test]
    fn matches_file_name() {
        assert_eq!(Matcher::from_file_name(["foo.txt", "bar.txt"].to_vec()).does_file_match(Path::new("a/b/c/foo.txt")), true);
        assert_eq!(Matcher::from_file_name(["foo.txt", "bar.txt"].to_vec()).does_file_match(Path::new("a/b/c/bar.txt")), true);
        assert_eq!(Matcher::from_file_name(["foo.txt", "bar.txt"].to_vec()).does_file_match(Path::new("a/b/c/bar.txt2")), false);
    }

    #[test]
    fn matches_folder_name() {
        assert_eq!(Matcher::from_folder_name("a").does_file_match(Path::new("a/b/c/foo.txt")), true);
        assert_eq!(Matcher::from_folder_name("b").does_file_match(Path::new("a/b/c/foo.txt")), true);
        assert_eq!(Matcher::from_folder_name("c").does_file_match(Path::new("a/b/c/foo.txt")), true);
        assert_eq!(Matcher::from_folder_name("foo").does_file_match(Path::new("a/b/c/foo.txt")), false);
    }
}