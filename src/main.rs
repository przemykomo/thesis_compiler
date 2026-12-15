// #![allow(warnings)]
pub mod abi;
pub mod ast;
pub mod csa;
pub mod diagnostics;
pub mod lexer;
pub mod lower;
pub mod parser;
pub mod tests;
use std::{ffi::CString, fs, process::Command};

use crate::{
    csa::perform_csa,
    diagnostics::{Diagnostic, print_diagnostics},
    lexer::Token,
    lower::lower_to_llvm,
    parser::parse_tokens,
};
use clap::Parser;
use llvm_sys::{
    core::LLVMContextDispose,
    target_machine::{LLVMCodeGenFileType, LLVMTargetMachineEmitToFile},
};
use logos::Logos;

#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    /// Input file
    #[arg(short, long)]
    input: String,

    /// Output file
    #[arg(short, long, required_unless_present = "emit_llvm")]
    output: Option<String>,

    /// Link libraries, passed to the linker
    #[arg(short)]
    l: Vec<String>,

    /// Optimization level, passed to LLVM
    #[arg(short = 'O', default_value_t = 2, value_parser = clap::value_parser!(u8).range(0..=3))]
    opt: u8,

    /// Dump LLVM module, skip compilation
    #[arg(long = "emit-llvm")]
    emit_llvm: bool,
}

fn main() {
    let args = Args::parse();
    let link = args.output.as_ref().map_or(false, |o| !o.ends_with(".o"));

    let source_file = args.input;
    let mut object_file;
    let exec_file;
    if link {
        object_file = args.output.clone().unwrap();
        object_file.push_str(".o");
        exec_file = Some(args.output.unwrap());
    } else if args.emit_llvm {
        object_file = "".to_owned();
        exec_file = None;
    } else {
        object_file = args.output.unwrap();
        exec_file = None;
    };

    let source =
        fs::read_to_string(&source_file).expect("Should have been able to read the source file.");

    if let Err(diagnostics) = compile(&object_file, &source, args.opt, args.emit_llvm) {
        let mut lines = vec![0];
        lines.extend(
            source
                .char_indices()
                .filter(|(_, c)| *c == '\n')
                .map(|(i, _)| i + 1),
        );
        lines.push(source.len());
        print_diagnostics(&diagnostics, &lines, &source);
        return;
    }

    if let Some(exec_file) = exec_file {
        let mut cmd = Command::new("cc");
        cmd.args([&object_file, "-o", &exec_file]);

        for mut lib in args.l {
            lib.insert_str(0, "-l");
            cmd.arg(lib);
        }

        cmd.status().expect("Couldn't link the executable.");
    }
}

pub fn compile(
    object_file: &str,
    source: &str,
    opt: u8,
    emit_llvm: bool,
) -> Result<(), Vec<Diagnostic>> {
    let lex = Token::lexer(&source).spanned();

    let mut tokens = Vec::new();
    let mut diagnostics = Vec::new();
    for (token, range) in lex {
        if let Ok(token) = token {
            tokens.push((token, range));
        } else {
            diagnostics.push(Diagnostic::InvalidToken { range });
        }
    }

    if !diagnostics.is_empty() {
        return Err(diagnostics);
    }

    let parsed_file = parse_tokens(tokens, &source);
    if !parsed_file.diagnostics.is_empty() {
        return Err(parsed_file.diagnostics);
    }

    let typed_ast = perform_csa(parsed_file, &source);

    if !typed_ast.diagnostics.is_empty() {
        return Err(typed_ast.diagnostics);
    }

    // println!("No errors detected.");

    let (context, machine, module) = lower_to_llvm(typed_ast, &source, opt);

    unsafe {
        if emit_llvm {
            llvm_sys::core::LLVMDumpModule(module);
        } else {
            let mut err_string = ::core::ptr::null_mut();
            let ret = LLVMTargetMachineEmitToFile(
                machine,
                module,
                CString::new(object_file).unwrap().as_ptr(),
                LLVMCodeGenFileType::LLVMObjectFile,
                &mut err_string,
            );

            if ret == 1 {
                panic!("emit object file");
                // panic!("{}", LLVMString::new(err_string));
            }
        }
        LLVMContextDispose(context);
    }

    Ok(())
}
