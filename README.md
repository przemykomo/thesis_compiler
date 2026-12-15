This repository contains the source code of a compiler for a new programming language.
Compiled programs can be linked with C-compatible libraries, to call their functions.
```rust
fn printf(format: *char, ...) -> i32;

fn main() -> i32 {
    printf("Hello world!\n");
    return 0;
}
```

## Supported targets
Currently only the `x86_64-pc-linux-gnu` target is supported.

## Building from source
Compiling the project requires Rust 1.96.1 or higher, which can be installed following the instructions under https://rust-lang.org/tools/install, as well as LLVM 23.1 installed system-wide. It can be downloaded from https://releases.llvm.org or installed from a linux repository.
The compiler can be built with:
```
$ cargo build --release
```
The resulting binary should be in the `target` subdirectory.

The compiler can also be run directly with cargo:
```
$ cargo run -- <arguments to the compiler>
```

## Usage
Use the `-i` flag to provide a source file to be compiled, and the `-o` flag to specify the output file name.
If the output file name ends with `.o`, linking is skipped.
Otherwise, an installed C compiler is used as a linker, to properly link with libc.
```
Usage: compiler [OPTIONS] --input <INPUT>

Options:
  -i, --input <INPUT>    Input file
  -o, --output <OUTPUT>  Output file
  -l <L>                 Link libraries, passed to the linker
  -O <OPT>               Optimization level, passed to LLVM [default: 2]
      --emit-llvm        Dump LLVM module, skip compilation
  -h, --help             Print help
  -V, --version          Print version
```

## Examples
Several examples are provided in the `examples` directory.
You can compile a choosen example and run the generated `out` file as such:
```
$ cargo run -- -i examples/hello_world.tc -o out
$ ./out
Hello world!
```

The `raylib_mouse` example requires [raylib](https://www.raylib.com/) to be installed and linked with as such:
```
$ cargo run -- -i examples/raylib_mouse.tc -o out -lraylib -lm
```
