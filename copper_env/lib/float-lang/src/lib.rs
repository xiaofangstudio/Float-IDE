//! CW Script 原生语言核心。
//!
//! 这是一份**从零用 Rust 实现**的语言运行时，目标是顶替原来跑在 V8 上的
//! TypeScript 解释器 + 「AST 转 JS」编译通道：
//!
//! * 不再依赖 JS：拥有自己的值模型、自己的堆、自己的调用栈
//! * 字节码虚拟机：不是树遍历，指令有紧凑编码，为后续 JIT / 指针腾出空间
//! * 一份核心两种形态：native（Tauri 里跑）+ wasm（浏览器 demo 里跑）
//!
//! 分层（自下而上）：
//!   token   词法
//!   ast     语法树
//!   parser  递归下降语法分析（行式 + 缩进块）
//!   value   值模型
//!   bytecode 字节码 + 编译器
//!   vm      虚拟机
//!   builtins 内建函数

pub mod aot;
pub mod api;
pub mod ast;
pub mod bigint;
pub mod builtins;
pub mod cancel;
/// CMO（Copper Motion）：场景 → MP4。图形底座只在 Windows 上编。
#[cfg(windows)]
pub mod cogl;
pub mod cmo;
/// COGAME 2D：窗口 + 帧循环 + 输入。
#[cfg(windows)]
pub mod cogame;
pub mod cogame2;
pub mod cogame3;
/// Windows 原生绘制底座（窗口 / DIB / GDI / ffmpeg 管道）。
#[cfg(windows)]
pub mod gfx;
/// 软件 3D：矩阵 + 光栅 + z-buffer（COGAME 3D 与 CMO 的 3D 舞台共用）。
#[cfg(windows)]
pub mod g3;

/// 图片解码：位图交给 ffmpeg，SVG 走自带的迷你光栅器。
#[cfg(windows)]
pub mod img;
/// float-lang crate 的绝对路径：IDE 在自己的进程里 AOT 时要用它做依赖路径。
pub const MANIFEST_DIR: &str = env!("CARGO_MANIFEST_DIR");
pub mod bytecode;
pub mod error;
pub mod host;
pub mod import;
pub mod jit;
pub mod limits;
pub mod macros;
pub mod packages;
pub mod parser;
pub mod sema;
pub mod stdlib;
pub mod tags;
pub mod token;
pub mod value;
pub mod vm;

pub use error::{FloatError, Span};
pub use parser::parse_program;
pub use value::Value;
pub use vm::{RunOutcome, Vm};
pub use api::{run_source, run_text};

/// 语义里明确支持的类型标注词。目前是"装饰性"的（和 TS 版一致），
/// 后续做渐进类型时这里会变成真的检查入口。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TypeName {
    Int,
    Float,
    Str,
    Bool,
    List,
    Dict,
    /// 指针：手动分配的格子
    Ptr,
    Var,
    /// 用户自定义类名等，暂时不检查
    Named,
}

impl TypeName {
    pub fn from_word(w: &str) -> Option<TypeName> {
        Some(match w {
            "int" => TypeName::Int,
            "float" => TypeName::Float,
            "str" => TypeName::Str,
            "bool" => TypeName::Bool,
            "list" => TypeName::List,
            "dict" => TypeName::Dict,
            "ptr" | "addr" => TypeName::Ptr,
            "var" => TypeName::Var,
            _ => return None,
        })
    }
}


