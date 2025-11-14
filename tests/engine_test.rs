mod init;

use peon::engine::builders::*;
use peon::engine::builders::copy_file_test_builder::CopyFileTestBuilder;
use peon::engine::config::*;
use peon::engine::matchers::*;
use peon::engine::Engine;
use std::io::Write;
use std::path::PathBuf;
use std::str::FromStr;

struct Fixture {
    pub root_folder_path : PathBuf
}

impl Fixture {
    pub fn new(test_name : &str, rules : Vec<Rule>) -> Fixture {
        init::init();

        let mut root_folder_path = PathBuf::from_str("tests_sandbox").unwrap();
        root_folder_path.push("engine");
        root_folder_path.push(test_name);

        let fixture = Fixture { root_folder_path };

        std::fs::create_dir_all(fixture.root_folder_path.as_path()).unwrap();
        std::fs::create_dir_all(fixture.get_source_folder_path().as_path()).unwrap();        
        std::fs::create_dir_all(fixture.get_destination_folder_path().as_path()).unwrap();        

        let mut config_data = ConfigData::new();
        for rule in rules.iter() {
            match &rule.builder {
                Builder::CopyFileTest(b) => {
                    if !b.include_extension.is_empty() {
                        config_data.ignores.push(format!("*.{}", b.include_extension));
                    }
                },
                _ => {}
            }
        }
        config_data.rules = rules;
        config_data.save_to_file(fixture.get_config_file_path().as_path()).unwrap();

        fixture
    }

    pub fn new_engine(&self) -> Engine {
        Engine::new_and_init(
            &self.get_source_folder_path().as_path(), 
            &self.get_destination_folder_path().as_path(),
            Some(self.get_config_file_path()),
            Some(self.get_history_file_path()),
            num_cpus::get(),
            false,
            false,
            false,
            false,
            None,
            None,
            None).unwrap()
    }

    pub fn touch_source_file(&self, name : &str) {
        let  path = PathBuf::from_iter([self.get_source_folder_path(), name.into()]);
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path).unwrap();
        // have to write something to update the modified time on windows
        f.write(&[0]).unwrap();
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

    pub fn get_config_file_path(&self) -> PathBuf {
        let mut config_file_path = self.root_folder_path.clone();
        config_file_path.push(peon::engine::DEFAULT_CONFIG_FILE_NAME);
        config_file_path
    }

    pub fn get_history_file_path(&self) -> PathBuf {
        let mut history_file_path = self.root_folder_path.clone();
        history_file_path.push(peon::engine::DEFAULT_HISTORY_FILE_NAME);
        history_file_path
    } 
}

#[test]
fn test_with_includes() {
    let fixture = Fixture::new(
        "test_include_changed", 
        vec!(
            Rule::new("copy",
                Matcher::FileExtension { file_extensions: vec!("bar".to_string()) },
                Builder::CopyFileTest(CopyFileTestBuilder {
                    destination_folder: "bars".to_string(),
                    include_extension: "inc".to_string()
                }))));

    fixture.touch_source_file("foo.bar");
    fixture.touch_source_file("a.inc");
    fixture.touch_source_file("b.inc");

    let mut engine = fixture.new_engine();
    assert_eq!(engine.run(), vec!("foo.bar"));
    assert_eq!(engine.run(), Vec::<String>::new());

    fixture.touch_source_file("foo.bar");
    assert_eq!(engine.run(), vec!("foo.bar"));
    assert_eq!(engine.run(), Vec::<String>::new());

    fixture.touch_source_file("a.inc");
    fixture.touch_source_file("b.inc");
    assert_eq!(engine.run(), vec!("foo.bar"));
    assert_eq!(engine.run(), Vec::<String>::new());    
}
