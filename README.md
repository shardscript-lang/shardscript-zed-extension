# ShardScript Zed Extension

Official [Zed](https://zed.dev) editor extension for the **ShardScript** programming language.

## Features

- **Language Server Integration**: Full LSP support via the native `lsp.exe`.
- **Diagnostics**: Real-time syntax errors and semantic checking published as diagnostics.
- **Go To Navigation**:
  - Jump to Definition (`textDocument/definition`)
  - Jump to Declaration (`textDocument/declaration`)
  - Jump to Type Definition (`textDocument/typeDefinition`)
  - Jump to Implementation (`textDocument/implementation`)
- **Find References & Highlights**: Find all references (`textDocument/references`) and document symbol highlights (`textDocument/documentHighlight`).
- **Hover & Tooltips**: Rich markdown hover tooltips showing function signatures, parameter lists, and docstrings, plus the evaluated value of numeric literals written with a volume suffix (`1KB`, `4MB`) or a base prefix (`0xFF`).
- **Auto-completion**: Member and keyword completions with trigger characters (`.` and `:`).
- **Signature Help**: Parameter info and active parameter hints while typing calls.
- **Refactoring / Rename**: Safe identifier renaming with `prepareRename` support across compilation units.
- **Semantic Tokens**: Rich semantic syntax highlighting (delta-encoded 5-tuple tokens: types, classes, structs, interfaces, functions, variables, parameters, properties, keywords, modifiers).
- **Inlay Hints**: Parameter name hints on call sites and inferred variable types for `:=` declarations.
- **Code Folding**: Structural brace folding ranges for functions, blocks, and type declarations.
- **Outline & Breadcrumbs**: Symbol outline panel and breadcrumb navigation (`@item`).
- **Bracket Matching & Indentation**: Auto-indent on `{`, outdent on `}`, matching parentheses and brackets.
- **Runnables**: Quick execution detection for `func Main()` entry points.

## Requirements & Building the LSP Server

The LSP server is built from the `shardscript-lsp` repository. It links dynamically against the ShardScript core library (`libShardScript.dll` on Windows, `libShardScript.so` on Linux), which must be available next to `lsp.exe`:

```powershell
# From the root of shardscript-lsp:
cmake -B build -G Ninja
ninja -C build lsp
```

The resulting executable is at `build/bin/lsp.exe`, with `libShardScript.dll` copied beside it by the build. If CMake cannot find the ShardScript build, pass `-DSHARDSCRIPT_LIB_DIR=<ShardScript build>/bin`.

## Installation in Zed

1. Open Zed.
2. Open the Command Palette (`Ctrl+Shift+P` on Windows/Linux or `Cmd+Shift+P` on macOS).
3. Run **`zed: install dev extension`**.
4. Select the `shardscript-zed-extension` directory:
   ```
   D:\repos\Rikitav\shardscript-zed-extension
   ```
5. Ensure `lsp.exe` (with `libShardScript.dll` beside it) is either:
   - In your system `PATH`, OR
   - Located at `D:\repos\Rikitav\shardscript-lsp\build\bin\lsp.exe`, OR
   - Configured in your Zed `settings.json`:
     ```json
     {
       "lsp": {
         "shardscript-lsp": {
           "binary": {
             "path": "D:\\repos\\Rikitav\\shardscript-lsp\\build\\bin\\lsp.exe"
           }
         }
       }
     }
     ```

## Project Structure

- `.github/workflows/sync-grammar.yml`: Syncs `languages/shardscript/highlights.scm` and the grammar `rev` in `extension.toml` from the tree-sitter repository.
- `extension.toml`: Extension manifest declaring language ID, LSP server registration, and metadata.
- `languages/shardscript/config.toml`: Language configuration (file extension `.shard`, comments, brackets, word delimiters).
- `languages/shardscript/highlights.scm`: Tree-sitter query for syntax highlighting (synced from `shardscript-tree-sitter`; do not edit by hand).
- `languages/shardscript/brackets.scm`: Tree-sitter query for bracket matching.
- `languages/shardscript/indents.scm`: Auto-indentation query rules.
- `languages/shardscript/outline.scm`: Symbol outline panel query definitions.
- `languages/shardscript/runnables.scm`: Entry-point runnable detection query.
- `src/lib.rs`: WebAssembly extension logic implementing `zed_extension_api::Extension`.
