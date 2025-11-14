mod init;

use peon::engine::history::{History, SaveChangesOutput};
use peon::engine::builders::*;
use std::path::PathBuf;
use std::str::FromStr;

struct Fixture {
    pub root_folder_path : PathBuf
}

impl Fixture {
    pub fn new(test_name : &str) -> Fixture {
        init::init();

        let mut root_folder_path = PathBuf::from_str("tests_sandbox").unwrap();
        root_folder_path.push("build_history");
        root_folder_path.push(test_name);

        let fixture = Fixture { root_folder_path };

        std::fs::create_dir_all(fixture.root_folder_path.as_path()).unwrap();
        std::fs::create_dir_all(fixture.get_source_folder_path().as_path()).unwrap();        
        std::fs::create_dir_all(fixture.get_destination_folder_path().as_path()).unwrap();        

        fixture
    }

    pub fn get_source_folder_path(&self) -> PathBuf {
        let mut source_folder_path = self.root_folder_path.clone();
        source_folder_path.push("source");
        source_folder_path
    }

    pub fn get_destination_folder_path(&self) -> PathBuf {
        let mut destination_folder_path = self.root_folder_path.clone();
        destination_folder_path.push("destination");
        destination_folder_path
    }

    pub fn get_source_file_path(&self, file_name : &str) -> PathBuf {
        let mut path = self.get_source_folder_path();
        path.push(file_name);
        path
    }

    pub fn get_destination_file_path(&self, file_name : &str) -> PathBuf {
        let mut path = self.get_destination_folder_path();
        path.push(file_name);
        path
    }

    pub fn build_file(&self, file_name : &str, builder_hash : BuilderHash) -> BuildFileOutput {
        let context = BuildFileContext::new(
            self.get_source_file_path(file_name).as_path(), 
            self.get_destination_file_path(file_name).as_path(),
            builder_hash);
        std::fs::OpenOptions::new().create(true).truncate(true).write(true).open(context.source_file_path.as_path()).unwrap();
        std::fs::OpenOptions::new().create(true).truncate(true).write(true).open(context.destination_file_path.as_path()).unwrap();
        BuildFileOutput::new(context)
    }

    pub fn build_file_with_includes(&self, file_name : &str, builder_hash : BuilderHash, includes : &[&str]) -> BuildFileOutput {
        let context = BuildFileContext::new(
            self.get_source_file_path(file_name).as_path(), 
            self.get_destination_file_path(file_name).as_path(),
            builder_hash);
        std::fs::OpenOptions::new().create(true).truncate(true).write(true).open(context.source_file_path.as_path()).unwrap();
        std::fs::OpenOptions::new().create(true).truncate(true).write(true).open(context.destination_file_path.as_path()).unwrap();
        let mut include_paths = vec!();
        for include in includes {
            let include_path = self.get_source_file_path(include);
            std::fs::OpenOptions::new().create(true).truncate(true).write(true).open(include_path.as_path()).unwrap();
            include_paths.push(include_path);
        }
        BuildFileOutput::new_with_includes(context, include_paths)
    }

    pub fn new_history(&self, remove_if_exists : bool) -> History {
        let mut path = self.root_folder_path.clone();
        path.push(peon::engine::DEFAULT_HISTORY_FILE_NAME);
        if remove_if_exists && path.exists() {
            std::fs::remove_file(path.as_path()).unwrap();
        }
        History::new(path.as_path()).unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        // std::fs::remove_dir_all(self.get_source_folder_path().as_path()).unwrap();
        // std::fs::remove_dir_all(self.get_destination_folder_path().as_path()).unwrap();
    }
}

#[test]
fn test_build_file_simple() {
    let fixture = Fixture::new("test_build_file_simple");
    let mut history = fixture.new_history(true);

    let built_files = vec!(fixture.build_file("foo.bar", 123));
    assert_eq!(history.save_changes(&built_files), SaveChangesOutput::builder().added_file_count(1).build());
    let built_files = vec!(fixture.build_file("foo.bar", 123));
    assert_eq!(history.save_changes(&built_files), SaveChangesOutput::builder().updated_file_count(1).build());
}

#[test]
fn test_build_file_with_includes() {
    let fixture = Fixture::new("test_build_file_with_includes");
    let mut history = fixture.new_history(true);

    let built_files = vec!(fixture.build_file_with_includes("foo.bar", 123, &["a.inc", "b.inc"]));
    assert_eq!(history.save_changes(&built_files), SaveChangesOutput::builder().added_file_count(1).added_include_count(2).added_file_include_count(2).build());
    let built_files = vec!(fixture.build_file_with_includes("foo.bar", 123, &["a.inc", "b.inc"]));
    assert_eq!(history.save_changes(&built_files), SaveChangesOutput::builder().updated_file_count(1).build());
}

#[test]
fn test_remove_includes() {
    let fixture = Fixture::new("test_remove_includes");
    let mut history = fixture.new_history(true);

    let built_files = vec!(
        fixture.build_file_with_includes("foo1.bar", 123, &["a.inc", "b.inc"]),
        fixture.build_file_with_includes("foo2.bar", 123, &["a.inc", "c.inc"]));
    assert_eq!(history.save_changes(&built_files), SaveChangesOutput::builder().added_file_count(2).added_include_count(3).added_file_include_count(4).build());

    let built_files = vec!(
        fixture.build_file_with_includes("foo1.bar", 123, &["a.inc"]),
        fixture.build_file_with_includes("foo2.bar", 123, &["c.inc"]));
    assert_eq!(history.save_changes(&built_files), SaveChangesOutput::builder().updated_file_count(2).removed_file_include_count(2).build());
}
