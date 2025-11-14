# Peon
------

A data pipeline tool. 

- Given a collection of loose and unorganized files will match and group them into a structured destination folder.
- Will build files according to matched rule.
- Only build files that are necessary by maintaining history.
- Support includes A->B->C

## Builders
---
### `CopyFile`
The simplest builder, will copy file and nothing else.

### `CopyJsonFile`
Copy file with optional JsonSchema validation.

### `ConvertTexture`
Resolve texture type and run [Texconv](https://github.com/microsoft/DirectXTex/wiki/texconv) or [Cmft](https://github.com/dariomanesku/cmft) with appropriate flags.

Texture types are resolved through a number of rules:
1. side-by-side `.mesh_material` files contain explicit texture names.
2. folder level attributes stored in `.texconv` file.

### `CompileShader`
Compile shaders using [Fxc](https://learn.microsoft.com/en-us/windows/win32/direct3dtools/fxc). Will handle `#include`

### `RunTool`
Run arbitrary tool exe that is expected to generate destination file.

### `ZipFolder`
Zip a collection of source files into a single destination file.

# Running Tests
---

```
cargo test
```
or
```
cargo nextest run
```

# Examples
----------

```
cargo run -- -s "C:/src" -d "c:/dst" -c ".peon-config" -t "c:/tools" -j "C:/json_schemas"
```
