# Peon

A data pipeline tool. 

- Given a collection of loose and unorganized files will match and group them into a structured destination folder.
- Will build files according to matched rule.
- Only build files that have changed.
- Support includes A->B->C

## Configuration

By convention `.peon-config.json` will be loaded from working directory. This can be overloaded with `--config`.

```
{
    "ignores": [ <Glob Pattern> ],
    "rules": [ <Rule> ]
}
```

Rule
```
{
    "ruleName": "string",
    "matcher": <Matcher>,
    "builder": <Builder"
}
```

File Extension Matcher
```
{
    "type": "fileExtension",
    "fileExtensions": [ <string> ]    
}
```

## Examples

All examples should be run from their folder to pickup the appropriate `peon-config.json` by convention. Will also write `peon.history` to that folder by convention.

## Builders

### `CopyFile`
The simplest builder, will copy file and nothing else.

#### Rule
```
{
    "ruleName": "CopyTxt",
    "matcher": {
        "type": "fileExtension",
        "fileExtensions": [
            "txt"
        ]    
    },
    "builder": {
        "type": "copyFile",
        "destinationFolder": "txt"
    }
}  
```

#### Example
```
<root>\peon\examples\copy_files> cargo run -- --source src --destination dst
```

### `CopyJsonFile`
Copy file with optional JsonSchema validation. If `schemaFileName` is configured then `--json-schema-folder-path` must be provided when running.

#### Rule
```
{
    "ruleName": "CopyPlayer",
    "matcher": {
        "type": "fileExtension",
        "fileExtensions": [
            "player"
        ]    
    },
    "builder": {
        "type": "copyJsonFile",
        "destinationFolder": "entities",
        "schemaFileName": "player-schema.json"                
    }
}
```

#### Example
```
<root>\peon\examples\copy_json_files> cargo run -- --source src --destination dst --json-schema-folder-path schemas
```

### `CompileShader`
Compile shaders using [Fxc](https://learn.microsoft.com/en-us/windows/win32/direct3dtools/fxc). Will handle `#include`.

#### Rule
```
{
    "ruleName": "CompileShader",
    "matcher": {
        "type": "fileExtension",
        "fileExtensions": [
            "hlsl"
        ]
    },
    "builder": {
        "type": "compileShader",
        "destinationFolder": "shaders",
        "destinationExtension": "fxco",
        "fxcExeName": "fxc.exe",
        "vertexShader": {
            "postfixes": ["_vs", "VS"],
            "profile": "vs_5_0"
        },
        "pixelShader": {
            "postfixes": ["_ps", "PS"],
            "profile": "ps_5_0"
        },
        "computeShader": {
            "postfixes": ["_cs"],
            "profile": "cs_5_0"
        },
        "enableStrictMode": true,
        "enableWarningsAsErrors": true,
        "enableDebuggingInformation": false,
        "enableOptimizations": true
    }
}
```

#### Example
Download and place `fxc.exe` from [Fxc](https://learn.microsoft.com/en-us/windows/win32/direct3dtools/fxc) into `compile_shaders/tools` folder.

```
<root>\peon\examples\compile_shaders> cargo run -- --source src --destination dst --tool-folder-path tools
```

### `ConvertTexture`
Resolve texture type and run [Texconv](https://github.com/microsoft/DirectXTex/wiki/texconv) or [Cmft](https://github.com/dariomanesku/cmft) with appropriate flags.

Texture types are resolved through a number of rules:
1. side-by-side `.mesh_material` files contain explicit texture names.
2. folder level attributes stored in `.texconv` file.

### `RunTool`
Run arbitrary tool exe that is expected to generate destination file.

### `ZipFolder`
Zip a collection of source files into a single destination file.

## Running Tests

```
cargo test
```
or
```
cargo nextest run
```



### Copy Files

```
<root>\peon\examples\copy_files> cargo run -- --source src --destination dst
```

### Copy Json Files

```
<root>\peon\examples\copy_json_files> cargo run -- --source src --destination dst --json-schema-folder-path schemas
```

### Compile Shaders

Download and place `fxc.exe` from [Fxc](https://learn.microsoft.com/en-us/windows/win32/direct3dtools/fxc) into `compile_shaders/tools` folder.

```
<root>\peon\examples\compile_shaders> cargo run -- --source src --destination dst --tool-folder-path tools
```
