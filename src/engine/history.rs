use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::error::Error;
use std::time::UNIX_EPOCH;
use serde::{Serialize, Deserialize};
use typed_builder::TypedBuilder;
use postcard;

use super::builders::{BuildFileOutput, BuilderHash};

pub fn get_last_write_time(path: &Path) -> Result<u128, std::io::Error> {
    match std::fs::metadata(path) {
        Ok(md) => {
            match md.modified() {
                Ok(modified_time) => Ok(modified_time.duration_since(UNIX_EPOCH).unwrap().as_millis()),
                Err(e) => Err(e)
            }
        }
        Err(e) => Err(e)
    }
}

pub fn get_last_write_time_with_fallback(path: &Path) -> u128 {
    match get_last_write_time(path) {
        Ok(time) => time,
        Err(e) => {
            log::error!("Failed to get metadata for '{}' ({})", path.display(), e);
            0
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "camelCase")]
pub struct File {
    pub builder_hash : BuilderHash,
    pub source_path : String,
    pub source_last_write_time : u128,
    pub destination_path : String,
    pub destination_last_write_time : u128,
    pub includes : Vec<String>
}

impl File {
    pub fn new(source_file_path : &str, destination_file_path : &str, builder_hash : BuilderHash) -> File {
        let mut file = File {
            builder_hash: 0,
            source_path: source_file_path.to_string(),
            source_last_write_time: 0,
            destination_path: destination_file_path.to_string(),
            destination_last_write_time : 0,
            includes : vec!()
        };
        file.update(destination_file_path, builder_hash);
        file
    }

    pub fn update(self: &mut File, destination_file_path : &str, builder_hash : BuilderHash) {
        self.builder_hash = builder_hash;        
        self.source_last_write_time = get_last_write_time_with_fallback(Path::new(self.source_path.as_str()));
        self.destination_path = destination_file_path.to_string();
        self.destination_last_write_time = get_last_write_time_with_fallback(Path::new(self.destination_path.as_str()));
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "camelCase")]
pub struct Include {
    pub path : String,
    pub last_write_time : u128
}

impl Include {
    pub fn new(path : &str) -> Include {
        let mut include = Include {
            path: path.to_string(),
            last_write_time: 0
        };
        include.update();
        include
    }

    pub fn update(self: &mut Include) {
        self.last_write_time = get_last_write_time_with_fallback(Path::new(self.path.as_str()));
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "camelCase")]
struct HistoryData {
    files : Vec<File>,
    includes : Vec<Include>
}

impl HistoryData {
    pub fn new() -> HistoryData {
        HistoryData {
            files : vec!(),
            includes : vec!()
        }
    }
}

pub struct History {
    pub path : PathBuf,
    files : Vec<Arc<Mutex<File>>>,
    includes : Vec<Arc<Mutex<Include>>>,
    source_path_to_file_map : HashMap<String, Arc<Mutex<File>>>,
    include_path_to_include_map : HashMap<String, Arc<Mutex<Include>>>,
    include_path_to_file_source_paths_map : HashMap<String, Vec<String>>,
}

#[derive(TypedBuilder, PartialEq, Eq, Debug)]
pub struct SaveChangesOutput {
    #[builder(default=0)]
    pub added_file_count : i32,
    #[builder(default=0)]
    pub updated_file_count : i32,
    #[builder(default=0)]
    pub added_include_count : i32,
    #[builder(default=0)]
    pub added_file_include_count : i32,
    #[builder(default=0)]
    pub removed_file_include_count : i32
}

impl History {
    fn new_with_data(path : &Path, data : HistoryData) -> History {
        let mut files : Vec<Arc<Mutex<File>>> = vec!();
        let mut includes : Vec<Arc<Mutex<Include>>> = vec!();
        let mut source_path_to_file_map = HashMap::<String, Arc<Mutex<File>>>::new();
        let mut include_path_to_include_map = HashMap::<String, Arc<Mutex<Include>>>::new();
        let mut include_path_to_file_source_paths_map = HashMap::<String, Vec<String>>::new();
        
        for file_data in data.files {
            let file = Arc::new(Mutex::new(file_data.clone()));
            files.push(file.clone());
            source_path_to_file_map.insert(file_data.source_path.clone(), file.clone());
            for include in file_data.includes {
                include_path_to_file_source_paths_map.entry(include).or_default().push(file_data.source_path.to_string());
            }
        }

        for include_data in data.includes {
            let path = Path::new(&include_data.path);
            if !path.exists() {
                log::warn!("Include file no longer exists (will be removed): '{}'", path.display());    
            }
            else {
                let include = Arc::new(Mutex::new(include_data.clone()));
                includes.push(include.clone());
                include_path_to_include_map.insert(include_data.path, include.clone());
            }
        }

        History {
            path : path.to_path_buf(),
            files,
            includes,
            source_path_to_file_map,
            include_path_to_include_map,
            include_path_to_file_source_paths_map,
        }
    }

    pub fn new(path : &Path) -> Result<History, Box<dyn Error>> {
        if !path.exists() {
            log::warn!("Creating New History at '{}'", path.display());
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            return Ok(History::new_with_data(path, HistoryData::new()))
        }

        log::info!("Loading History from '{}'", path.display());        
        match std::fs::read(path) {
            Ok(bytes) => {
                match postcard::from_bytes::<HistoryData>(&bytes) {
                    Ok(data) => {
                        Ok(History::new_with_data(path, data))                
                    }
                    Err(e) => {
                        log::error!("Failed to read data from '{}' : {:?}", path.display(), e);
                        Err(Box::new(e))
                    }
                }
            },
            Err(e) => {
                log::error!("Failed to read history '{}' : {:?}", path.display(), e);
                Err(Box::new(e))
            }
        }
    }    

    pub fn try_get_source_file(&self, source_file_path : &Path) -> Option<File> {
        if let Some(source_path_str) = source_file_path.as_os_str().to_str() {
            self.source_path_to_file_map.get(source_path_str).map(|file| file.lock().unwrap().clone())
        }
        else {
            log::error!("Source file path not convertable to str : '{}'", source_file_path.display());
            None
        }
    }

    pub fn get_all_includes(&self) -> Vec<Include> {
        self.includes.iter().map(|i| i.lock().unwrap().clone()).collect()
    }

    pub fn update_include_and_get_all_files(&self, include : &Include) -> Vec<File> {
        self.include_path_to_include_map.get(include.path.as_str()).unwrap().lock().unwrap().update();

        let mut files = vec!();
        if let Some(file_source_paths) = self.include_path_to_file_source_paths_map.get(include.path.as_str()) {
            for file_source_path in file_source_paths {
                files.push(self.source_path_to_file_map.get(file_source_path).unwrap().lock().unwrap().clone());
            }
        }
        files
    }

    pub fn save_changes(&mut self, built_files : &[BuildFileOutput]) -> SaveChangesOutput {
        let mut output = SaveChangesOutput::builder().build();

        for built_file in built_files {   
            let mut add_or_update_source_file = |source_path : &Path| {
                if let Some(source_path_str) = source_path.as_os_str().to_str() {
                    if let Some(file) = self.add_or_update_file(source_path_str, built_file.context.destination_file_path.as_path(), built_file.context.builder_hash, &mut output) {
                        self.add_or_update_includes(built_file, source_path_str, file, &mut output);
                    }
                }
                else {
                    log::error!("Source file path not convertable to str : '{}'", source_path.display());
                }    
            };
            
            add_or_update_source_file(built_file.context.source_file_path.as_path());

            // bundled files are typically side-by-side files included in a zip. they are "built" as well along with 
            // the source file that triggerd the build.
            for bundled_file in built_file.bunded_files.iter() {
                add_or_update_source_file(bundled_file.as_path());
            }
        }

        // save to a temp file and rename afterwords to avoid corrupting history if program aborts while writing.
        let mut temp_path = self.path.clone();
        temp_path.set_extension(temp_path.extension().unwrap_or(std::ffi::OsStr::new("")).to_string_lossy().to_string() + ".tmp");
        match std::fs::OpenOptions::new().create(true).truncate(true).write(true).open(&temp_path) {
            Ok(mut file) => {
                let bytes : Vec<u8> = postcard::to_stdvec(&self.to_data()).unwrap();
                match file.write_all(&bytes) {
                    Ok(_) => {
                        log::debug!("History saved to '{}' : {:?}", self.path.display(), output);
                    },
                    Err(e) => {
                        log::error!("Failed to write data to '{}' : {:?}", self.path.display(), e);
                    }
                }
            },
            Err(e) => {
                log::error!("Failed to open file to write history '{}' : {:?}", self.path.display(), e);
            }
        }
        std::fs::copy(temp_path.clone(), self.path.clone()).expect("copy temp history failed");
        std::fs::remove_file(temp_path).expect("remove temp history failed");

        output
    }

    fn to_data(&self) -> HistoryData {
        let files = self.files.iter().map(|f| f.lock().unwrap().clone()).collect();
        let includes = self.includes.iter().map(|i| i.lock().unwrap().clone()).collect();
        HistoryData{ files, includes }
    }

    fn add_or_update_file(&mut self, source_path_str : &str, destination_file_path : &Path, builder_hash : BuilderHash, output : &mut SaveChangesOutput) -> Option<Arc<Mutex<File>>> {
        if let Some(destination_path_str) = destination_file_path.as_os_str().to_str() {
            match self.source_path_to_file_map.get_mut(source_path_str) {
                Some(file) => {
                    file.lock().unwrap().update(destination_path_str, builder_hash);
                    output.updated_file_count += 1;
                    return Some(file.clone());
                },
                None => {
                    let new_file = Arc::new(Mutex::new(File::new(source_path_str, destination_path_str, builder_hash)));
                    self.files.push(new_file.clone());
                    self.source_path_to_file_map.insert(source_path_str.to_string(), new_file.clone());
                    output.added_file_count += 1;
                    return Some(new_file);
                }
            }
        }
        else {
            log::error!("Destination file path not convertable to str : '{}'", destination_file_path.display());
        }
        None
    }

    fn add_or_update_includes(&mut self, built_file : &BuildFileOutput, source_path_str : &str, file : Arc<Mutex<File>>, output : &mut SaveChangesOutput) {
        let old_include_paths : Vec<String> = file.lock().unwrap().includes.iter().map(|inc| inc.to_string()).collect();
        let new_include_paths : Vec<&str> = built_file.includes.iter().filter_map(|inc| {
            if let Some(include_path_str) = inc.as_os_str().to_str() {
                Some(include_path_str)
            }
            else {
                log::error!("Include file path not convertable to str : '{}'", inc.display());
                None
            }
        }).collect();

        for new_include_path in &new_include_paths {
            if !old_include_paths.iter().any(|old_include_path| old_include_path == new_include_path) {
                if !self.include_path_to_include_map.contains_key(*new_include_path) {
                    let new_include = Arc::new(Mutex::new(Include::new(new_include_path)));
                    self.includes.push(new_include.clone());
                    self.include_path_to_include_map.insert(new_include_path.to_string(), new_include.clone());
                    output.added_include_count += 1;
                }
                file.lock().unwrap().includes.push(new_include_path.to_string());
                self.include_path_to_file_source_paths_map.entry(new_include_path.to_string()).or_default().push(source_path_str.to_string());
                output.added_file_include_count += 1;
            }
        }

        let remove_include_paths : Vec<&str> = old_include_paths.iter().filter_map(|old_inc| {
            if !new_include_paths.iter().any(|new_include_path| *new_include_path == old_inc.as_str()) {
                return Some(old_inc.as_str());
            }
            None
        }).collect();
        for remove_inc in remove_include_paths {
            let mut locked_file = file.lock().unwrap();
            {
                // remove from the file's internal list of includes
                let remove_pos = locked_file.includes.iter().position(|inc| inc == remove_inc).unwrap();
                locked_file.includes.remove( remove_pos);
            }
            {
                // remove from the include_path_to_file_source_paths_map
                if let Some(old_source_paths) = self.include_path_to_file_source_paths_map.get_mut(remove_inc) {
                    let remove_pos = old_source_paths.iter().position(|old_source_path| old_source_path == source_path_str).unwrap();
                    old_source_paths.remove( remove_pos);
                }
            }
            output.removed_file_include_count += 1;
        }
    }
}
