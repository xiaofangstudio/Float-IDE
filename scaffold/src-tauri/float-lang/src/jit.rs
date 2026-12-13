//! 原生执行：AST → Cranelift IR → 机器码，在设备上直接跑。
//! 覆盖整数运算、局部变量、if/while/for range/break/continue、函数与 print。
//! 超出范围（字符串运算、容器、类、异常…）返回 Unsupported，调用方回退字节码 VM。

use std::collections::HashMap;
use std::rc::Rc;

use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{types, AbiParam, Block, InstBuilder, Signature, StackSlot, StackSlotData, StackSlotKind, Value};
use cranelift_codegen::settings::{self, Configurable};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::{default_libcall_names, DataDescription, DataId, FuncId, Linkage, Module};

use crate::ast::{AssignOp, Expr, ExprKind, Op, Program, Stmt, StmtKind, Target};

pub enum Outcome {
    Done,
    Unsupported,
}

struct Unsup;
type R<T> = Result<T, Unsup>;

thread_local! {
    static JBUF: std::cell::RefCell<String> = std::cell::RefCell::new(String::new());
}

fn jput(s: &str) {
    JBUF.with(|b| {
        let mut b = b.borrow_mut();
        b.push_str(s);
        b.push('\n');
    });
}

pub fn take_output() -> String {
    JBUF.with(|b| std::mem::take(&mut *b.borrow_mut()))
}

extern "C" fn h_print_int(v: i64) {
    jput(&v.to_string());
}

extern "C" fn h_print_str(p: *const u8, n: i64) {
    if n < 0 {
        return;
    }
    let s = unsafe { std::slice::from_raw_parts(p, n as usize) };
    jput(&String::from_utf8_lossy(s));
}

extern "C" fn h_div(a: i64, b: i64) -> i64 {
    if b == 0 {
        jput("除数不能为 0");
        return 0;
    }
    a.wrapping_div(b)
}

extern "C" fn h_mod(a: i64, b: i64) -> i64 {
    if b == 0 {
        jput("除数不能为 0");
        return 0;
    }
    a.wrapping_rem(b)
}

fn num(e: &Expr) -> R<i64> {
    match &e.kind {
        ExprKind::Int(i) => Ok(*i),
        ExprKind::Num(f) if f.fract() == 0.0 && f.abs() < 9.2e18 => Ok(*f as i64),
        _ => Err(Unsup),
    }
}

fn collect_strs(e: &Expr, out: &mut Vec<Rc<str>>) {
    match &e.kind {
        ExprKind::Str(s) => out.push(s.clone()),
        ExprKind::Un { a, .. } => collect_strs(a, out),
        ExprKind::Bin { a, b, .. } => {
            collect_strs(a, out);
            collect_strs(b, out);
        }
        ExprKind::Ternary { cond, a, b } => {
            collect_strs(cond, out);
            collect_strs(a, out);
            collect_strs(b, out);
        }
        ExprKind::Idx { obj, index } => {
            collect_strs(obj, out);
            collect_strs(index, out);
        }
        ExprKind::Slice { obj, from, to } => {
            collect_strs(obj, out);
            if let Some(f) = from {
                collect_strs(f, out);
            }
            if let Some(t) = to {
                collect_strs(t, out);
            }
        }
        ExprKind::Member { obj, .. } => collect_strs(obj, out),
        ExprKind::Call { callee, args } => {
            collect_strs(callee, out);
            for a in args {
                collect_strs(a, out);
            }
        }
        ExprKind::List(items) => {
            for i in items {
                collect_strs(i, out);
            }
        }
        _ => {}
    }
}

fn collect_strs_stmts(stmts: &[Stmt], out: &mut Vec<Rc<str>>) {
    for s in stmts {
        match &s.kind {
            StmtKind::Decl { init, .. } => {
                if let Some(e) = init {
                    collect_strs(e, out);
                }
            }
            StmtKind::Assign { value, .. } => collect_strs(value, out),
            StmtKind::Print(a) | StmtKind::Report(a) | StmtKind::Debug { args: a, .. } => {
                for e in a {
                    collect_strs(e, out);
                }
            }
            StmtKind::If { branches, else_body } => {
                for (c, b) in branches {
                    if let Some(c) = c {
                        collect_strs(c, out);
                    }
                    collect_strs_stmts(b, out);
                }
                if let Some(b) = else_body {
                    collect_strs_stmts(b, out);
                }
            }
            StmtKind::While { cond, body } => {
                collect_strs(cond, out);
                collect_strs_stmts(body, out);
            }
            StmtKind::IfOut(c) | StmtKind::Throw(c) => collect_strs(c, out),
            StmtKind::Repeat { count, body } => {
                collect_strs(count, out);
                collect_strs_stmts(body, out);
            }
            StmtKind::ForRange { from, to, step, body, .. } => {
                if let Some(f) = from {
                    collect_strs(f, out);
                }
                collect_strs(to, out);
                if let Some(s) = step {
                    collect_strs(s, out);
                }
                collect_strs_stmts(body, out);
            }
            StmtKind::FuncDef { body, .. } => collect_strs_stmts(body, out),
            StmtKind::Return(Some(e)) => collect_strs(e, out),
            StmtKind::Group(g) => collect_strs_stmts(g, out),
            _ => {}
        }
    }
}

struct Cx<'a, 'b> {
    module: &'a mut JITModule,
    fb: &'a mut FunctionBuilder<'b>,
    vars: HashMap<Rc<str>, StackSlot>,
    loops: Vec<(Block, Block)>,
    funcs: HashMap<String, FuncId>,
    strs: HashMap<Rc<str>, DataId>,
    print_int: FuncId,
    print_str: FuncId,
    div: FuncId,
    rem: FuncId,
    ret_ty: Option<Value>,
    tc: cranelift_codegen::isa::TargetFrontendConfig,
}

impl<'a, 'b> Cx<'a, 'b> {
    fn slot_for(&mut self, name: &Rc<str>) -> StackSlot {
        if let Some(s) = self.vars.get(name) {
            return *s;
        }
        let s = self.fb.create_sized_stack_slot(StackSlotData::new(StackSlotKind::ExplicitSlot, 8, 3));
        self.vars.insert(name.clone(), s);
        s
    }

    fn load_var(&mut self, name: &Rc<str>) -> R<Value> {
        let s = *self.vars.get(name).ok_or(Unsup)?;
        Ok(self.fb.ins().stack_load(types::I64, types::I64, s, 0))
    }

    fn store_var(&mut self, name: &Rc<str>, v: Value) {
        let s = self.slot_for(name);
        self.fb.ins().stack_store(types::I64, v, s, 0);
    }

    fn bool_of(&mut self, v: Value) -> Value {
        let zero = self.fb.ins().iconst(types::I64, 0);
        let c = self.fb.ins().icmp(IntCC::NotEqual, v, zero);
        self.fb.ins().uextend(types::I64, c)
    }

    fn call2(&mut self, id: FuncId, a: Value, b: Value) -> Value {
        let f = self.module.declare_func_in_func(id, self.fb.func);
        let call = self.fb.ins().call(f, &[a, b]);
        self.fb.inst_results(call)[0]
    }

    fn expr(&mut self, e: &Expr) -> R<Value> {
        Ok(match &e.kind {
            ExprKind::Int(i) => self.fb.ins().iconst(types::I64, *i),
            ExprKind::Num(f) if f.fract() == 0.0 => self.fb.ins().iconst(types::I64, *f as i64),
            ExprKind::Bool(b) => self.fb.ins().iconst(types::I64, if *b { 1 } else { 0 }),
            ExprKind::Var(n) => self.load_var(n)?,
            ExprKind::Un { op, a } => {
                let v = self.expr(a)?;
                match op {
                    Op::Neg => self.fb.ins().ineg(v),
                    Op::Not => {
                        let z = self.fb.ins().iconst(types::I64, 0);
                        let c = self.fb.ins().icmp(IntCC::Equal, v, z);
                        self.fb.ins().uextend(types::I64, c)
                    }
                    Op::BitNot => self.fb.ins().bnot(v),
                    _ => return Err(Unsup),
                }
            }
            ExprKind::Bin { op, a, b } => {
                let x = self.expr(a)?;
                let y = self.expr(b)?;
                match op {
                    Op::Add => self.fb.ins().iadd(x, y),
                    Op::Sub => self.fb.ins().isub(x, y),
                    Op::Mul => self.fb.ins().imul(x, y),
                    Op::Div => self.call2(self.div, x, y),
                    Op::Mod => self.call2(self.rem, x, y),
                    Op::BitAnd => self.fb.ins().band(x, y),
                    Op::BitOr => self.fb.ins().bor(x, y),
                    Op::BitXor => self.fb.ins().bxor(x, y),
                    Op::Shl => self.fb.ins().ishl(x, y),
                    Op::Shr => self.fb.ins().sshr(x, y),
                    Op::And => {
                        let bx = self.bool_of(x);
                        let by = self.bool_of(y);
                        self.fb.ins().band(bx, by)
                    }
                    Op::Or => {
                        let bx = self.bool_of(x);
                        let by = self.bool_of(y);
                        self.fb.ins().bor(bx, by)
                    }
                    Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge => {
                        let cc = match op {
                            Op::Eq => IntCC::Equal,
                            Op::Ne => IntCC::NotEqual,
                            Op::Lt => IntCC::SignedLessThan,
                            Op::Le => IntCC::SignedLessThanOrEqual,
                            Op::Gt => IntCC::SignedGreaterThan,
                            _ => IntCC::SignedGreaterThanOrEqual,
                        };
                        let c = self.fb.ins().icmp(cc, x, y);
                        self.fb.ins().uextend(types::I64, c)
                    }
                    _ => return Err(Unsup),
                }
            }
            ExprKind::Ternary { cond, a, b } => {
                let c = self.expr(cond)?;
                let then_b = self.fb.create_block();
                let else_b = self.fb.create_block();
                let join = self.fb.create_block();
                self.fb.append_block_param(join, types::I64);
                let zero = self.fb.ins().iconst(types::I64, 0);
                let nz = self.fb.ins().icmp(IntCC::NotEqual, c, zero);
                self.fb.ins().brif(nz, then_b, &[], else_b, &[]);
                self.fb.switch_to_block(then_b);
                let va = self.expr(a)?;
                self.fb.ins().jump(join, &[va.into()]);
                self.fb.switch_to_block(else_b);
                let vb = self.expr(b)?;
                self.fb.ins().jump(join, &[vb.into()]);
                self.fb.switch_to_block(join);
                self.fb.block_params(join)[0]
            }
            ExprKind::Call { callee, args } => match &callee.kind {
                ExprKind::Var(name) if name.as_ref() == "int" && args.len() == 1 => self.expr(&args[0])?,
                ExprKind::Var(name) => {
                    let id = *self.funcs.get(name.as_ref()).ok_or(Unsup)?;
                    let mut vals = Vec::new();
                    for a in args {
                        vals.push(self.expr(a)?);
                    }
                    let f = self.module.declare_func_in_func(id, self.fb.func);
                    let call = self.fb.ins().call(f, &vals);
                    match self.fb.inst_results(call).first() {
                        Some(v) => *v,
                        None => return Err(Unsup),
                    }
                }
                _ => return Err(Unsup),
            },
            _ => return Err(Unsup),
        })
    }

    fn print_one(&mut self, e: &Expr) -> R<()> {
        match &e.kind {
            ExprKind::Str(s) => {
                let id = *self.strs.get(s).ok_or(Unsup)?;
                let gv = self.module.declare_data_in_func(id, self.fb.func);
                let ptr = self.fb.ins().symbol_value(types::I64, gv);
                let n = self.fb.ins().iconst(types::I64, s.len() as i64);
                let f = self.module.declare_func_in_func(self.print_str, self.fb.func);
                self.fb.ins().call(f, &[ptr, n]);
            }
            _ => {
                let v = self.expr(e)?;
                let f = self.module.declare_func_in_func(self.print_int, self.fb.func);
                self.fb.ins().call(f, &[v]);
            }
        }
        Ok(())
    }

    fn stmt(&mut self, s: &Stmt) -> R<()> {
        match &s.kind {
            StmtKind::Nop => {}
            StmtKind::Decl { name, init, .. } => {
                let slot = self.slot_for(name);
                let v = match init {
                    Some(e) => self.expr(e)?,
                    None => self.fb.ins().iconst(types::I64, 0),
                };
                self.fb.ins().stack_store(types::I64, v, slot, 0);
            }
            StmtKind::Assign { target, op, value } => {
                let name = match target {
                    Target::Var(n) => n.clone(),
                    _ => return Err(Unsup),
                };
                let cur = if matches!(op, AssignOp::Set) { None } else { Some(self.load_var(&name)?) };
                let v = self.expr(value)?;
                let out = match (op, cur) {
                    (AssignOp::Set, _) => v,
                    (AssignOp::Add, Some(c)) => self.fb.ins().iadd(c, v),
                    (AssignOp::Sub, Some(c)) => self.fb.ins().isub(c, v),
                    (AssignOp::Mul, Some(c)) => self.fb.ins().imul(c, v),
                    (AssignOp::Div, Some(c)) => self.call2(self.div, c, v),
                    (AssignOp::Mod, Some(c)) => self.call2(self.rem, c, v),
                    _ => return Err(Unsup),
                };
                self.store_var(&name, out);
            }
            StmtKind::IncDec { target, delta, .. } => {
                let name = match target {
                    Target::Var(n) => n.clone(),
                    _ => return Err(Unsup),
                };
                let c = self.load_var(&name)?;
                let d = self.fb.ins().iconst(types::I64, *delta as i64);
                let v = self.fb.ins().iadd(c, d);
                self.store_var(&name, v);
            }
            StmtKind::Print(args) => {
                if args.len() != 1 {
                    return Err(Unsup);
                }
                self.print_one(&args[0])?;
            }
            StmtKind::If { branches, else_body } => {
                let end = self.fb.create_block();
                for (cond, body) in branches {
                    let hit = self.fb.create_block();
                    let next = self.fb.create_block();
                    match cond {
                        Some(c) => {
                            let v = self.expr(c)?;
                            self.fb.ins().brif(v, hit, &[], next, &[]);
                        }
                        None => {
                            self.fb.ins().jump(hit, &[]);
                        }
                    }
                    self.fb.switch_to_block(hit);
                    self.block(body)?;
                    self.fb.ins().jump(end, &[]);
                    self.fb.switch_to_block(next);
                }
                if let Some(b) = else_body {
                    self.block(b)?;
                }
                self.fb.ins().jump(end, &[]);
                self.fb.switch_to_block(end);
            }
            StmtKind::While { cond, body } => {
                let head = self.fb.create_block();
                let body_b = self.fb.create_block();
                let exit = self.fb.create_block();
                self.fb.ins().jump(head, &[]);
                self.fb.switch_to_block(head);
                let c = self.expr(cond)?;
                self.fb.ins().brif(c, body_b, &[], exit, &[]);
                self.fb.switch_to_block(body_b);
                self.loops.push((exit, head));
                self.block(body)?;
                self.loops.pop();
                self.fb.ins().jump(head, &[]);
                self.fb.switch_to_block(exit);
            }
            StmtKind::ForRange { var, from, to, step, inclusive, body } => {
                let from_v = match from {
                    Some(e) => self.expr(e)?,
                    None => self.fb.ins().iconst(types::I64, 0),
                };
                let slot = self.slot_for(var);
                self.fb.ins().stack_store(types::I64, from_v, slot, 0);
                let to_v = self.expr(to)?;
                let step_v = match step {
                    Some(e) => self.expr(e)?,
                    None => self.fb.ins().iconst(types::I64, 1),
                };
                let head = self.fb.create_block();
                let body_b = self.fb.create_block();
                let step_b = self.fb.create_block();
                let exit = self.fb.create_block();
                self.fb.ins().jump(head, &[]);
                self.fb.switch_to_block(head);
                let cur = self.fb.ins().stack_load(types::I64, types::I64, slot, 0);
                let cc = if *inclusive { IntCC::SignedLessThanOrEqual } else { IntCC::SignedLessThan };
                let c = self.fb.ins().icmp(cc, cur, to_v);
                self.fb.ins().brif(c, body_b, &[], exit, &[]);
                self.fb.switch_to_block(body_b);
                self.loops.push((exit, step_b));
                self.block(body)?;
                self.loops.pop();
                self.fb.ins().jump(step_b, &[]);
                self.fb.switch_to_block(step_b);
                let cur2 = self.fb.ins().stack_load(types::I64, types::I64, slot, 0);
                let nv = self.fb.ins().iadd(cur2, step_v);
                self.fb.ins().stack_store(types::I64, nv, slot, 0);
                self.fb.ins().jump(head, &[]);
                self.fb.switch_to_block(exit);
            }
            StmtKind::Break => {
                let (brk, _) = *self.loops.last().ok_or(Unsup)?;
                self.fb.ins().jump(brk, &[]);
                let dead = self.fb.create_block();
                self.fb.switch_to_block(dead);
            }
            StmtKind::Continue => {
                let (_, cont) = *self.loops.last().ok_or(Unsup)?;
                self.fb.ins().jump(cont, &[]);
                let dead = self.fb.create_block();
                self.fb.switch_to_block(dead);
            }
            StmtKind::IfOut(c) => {
                let (brk, _) = *self.loops.last().ok_or(Unsup)?;
                let v = self.expr(c)?;
                let out_b = self.fb.create_block();
                let next = self.fb.create_block();
                self.fb.ins().brif(v, out_b, &[], next, &[]);
                self.fb.switch_to_block(out_b);
                self.fb.ins().jump(brk, &[]);
                self.fb.switch_to_block(next);
            }
            StmtKind::Return(e) => {
                let v = match e {
                    Some(e) => self.expr(e)?,
                    None => self.fb.ins().iconst(types::I64, 0),
                };
                self.ret_ty = Some(v);
                self.fb.ins().return_(&[v]);
                let dead = self.fb.create_block();
                self.fb.switch_to_block(dead);
            }
            StmtKind::ExprStmt(e) => {
                self.expr(e)?;
            }
            StmtKind::Group(g) => self.block(g)?,
            StmtKind::FuncDef { .. } => {}
            _ => return Err(Unsup),
        }
        Ok(())
    }

    fn block(&mut self, stmts: &[Stmt]) -> R<()> {
        for s in stmts {
            self.stmt(s)?;
        }
        Ok(())
    }
}

fn fn_sig(module: &mut JITModule, params: usize) -> Signature {
    let mut sig = module.make_signature();
    for _ in 0..params {
        sig.params.push(AbiParam::new(types::I64));
    }
    sig.returns.push(AbiParam::new(types::I64));
    sig
}

pub fn run(prog: &Program) -> Result<Outcome, String> {
    let mut strings: Vec<Rc<str>> = Vec::new();
    collect_strs_stmts(&prog.body, &mut strings);
    strings.sort();
    strings.dedup();

    let mut flag_builder = settings::builder();
    flag_builder.set("opt_level", "speed").map_err(|e| e.to_string())?;
    flag_builder.set("is_pic", "true").ok();
    let isa = cranelift_native::builder()
        .map_err(|e| e.to_string())?
        .finish(settings::Flags::new(flag_builder))
        .map_err(|e| e.to_string())?;
    let mut jb = JITBuilder::with_isa(isa, default_libcall_names());
    jb.symbol("co_print_int", h_print_int as *const u8);
    jb.symbol("co_print_str", h_print_str as *const u8);
    jb.symbol("co_div", h_div as *const u8);
    jb.symbol("co_rem", h_mod as *const u8);
    let mut module = JITModule::new(jb);
    let tc = module.target_config();

    let mut sig = module.make_signature();
    sig.params.push(AbiParam::new(types::I64));
    let print_int = module.declare_function("co_print_int", Linkage::Import, &sig).map_err(|e| e.to_string())?;
    let mut sig2 = module.make_signature();
    sig2.params.push(AbiParam::new(types::I64));
    sig2.params.push(AbiParam::new(types::I64));
    sig2.returns.push(AbiParam::new(types::I64));
    let print_str = module.declare_function("co_print_str", Linkage::Import, &sig2).map_err(|e| e.to_string())?;
    let div = module.declare_function("co_div", Linkage::Import, &sig2).map_err(|e| e.to_string())?;
    let rem = module.declare_function("co_rem", Linkage::Import, &sig2).map_err(|e| e.to_string())?;

    let mut strs = HashMap::new();
    for (i, s) in strings.iter().enumerate() {
        let id = module.declare_data(&format!("s{i}"), Linkage::Local, false, false).map_err(|e| e.to_string())?;
        let mut d = DataDescription::new();
        d.define(s.as_bytes().to_vec().into());
        module.define_data(id, &d).map_err(|e| e.to_string())?;
        strs.insert(s.clone(), id);
    }

    let mut funcs = HashMap::new();
    let mut user = Vec::new();
    for s in &prog.body {
        if let StmtKind::FuncDef { name, params, body, .. } = &s.kind {
            let fsig = fn_sig(&mut module, params.len());
            let id = module.declare_function(name.as_ref(), Linkage::Local, &fsig).map_err(|e| e.to_string())?;
            funcs.insert(name.to_string(), id);
            user.push((id, fsig, params.clone(), body.clone()));
        }
    }

    let main_sig = fn_sig(&mut module, 0);
    let main_id = module
        .declare_function("co_main", Linkage::Export, &main_sig)
        .map_err(|e| e.to_string())?;

    let mut fctx = FunctionBuilderContext::new();

    for (id, sig, params, body) in &user {
        let mut ctx = module.make_context();
        ctx.func.signature = sig.clone();
        let mut fb = FunctionBuilder::new(&mut ctx.func, &mut fctx);
        let entry = fb.create_block();
        fb.append_block_params_for_function_params(entry);
        fb.switch_to_block(entry);
        let vals: Vec<Value> = fb.block_params(entry).to_vec();
        {
            let mut cx = Cx {
                module: &mut module,
                fb: &mut fb,
                vars: HashMap::new(),
                loops: Vec::new(),
                funcs: funcs.clone(),
                strs: strs.clone(),
                print_int,
                print_str,
                div,
                rem,
                ret_ty: None,
                tc,
            };
            for (p, v) in params.iter().zip(vals) {
                let slot = cx.slot_for(&p.name);
                cx.fb.ins().stack_store(types::I64, v, slot, 0);
            }
            if cx.block(body).is_err() {
                let zero = cx.fb.ins().iconst(types::I64, 0);
                cx.fb.ins().return_(&[zero]);
            }
            if cx.fb.current_block().is_some() {
                let zero = cx.fb.ins().iconst(types::I64, 0);
                cx.fb.ins().return_(&[zero]);
            }
        }
        fb.seal_all_blocks();
        fb.seal_all_blocks();
    fb.finalize(tc);
        module.define_function(*id, &mut ctx).map_err(|e| e.to_string())?;
        module.clear_context(&mut ctx);
    }

    let mut ctx = module.make_context();
    let msig = fn_sig(&mut module, 0);
    ctx.func.signature = msig;
    let mut fb = FunctionBuilder::new(&mut ctx.func, &mut fctx);
    let entry = fb.create_block();
    fb.switch_to_block(entry);
    {
        let mut cx = Cx {
            module: &mut module,
            fb: &mut fb,
            vars: HashMap::new(),
            loops: Vec::new(),
            funcs,
            strs,
            print_int,
            print_str,
            div,
            rem,
            ret_ty: None,
            tc,
        };
        match cx.block(&prog.body) {
            Ok(()) => {
                let zero = cx.fb.ins().iconst(types::I64, 0);
                cx.fb.ins().return_(&[zero]);
            }
            Err(Unsup) => return Ok(Outcome::Unsupported),
        }
    }
    fb.seal_all_blocks();
    fb.finalize(tc);
    module.define_function(main_id, &mut ctx).map_err(|e| e.to_string())?;
    module.clear_context(&mut ctx);
    module.finalize_definitions().map_err(|e| e.to_string())?;
    let code = module.get_finalized_function(main_id);
    let f: extern "C" fn() -> i64 = unsafe { std::mem::transmute(code) };
    f();
    Ok(Outcome::Done)
}

/// 给 IDE 的入口：能编译成机器码就跑，跑不了返回 None 让 VM 接管。
pub fn try_run(file: &str, src: &str, base: Option<&std::path::Path>) -> Option<crate::vm::RunOutcome> {
    let prepared = crate::api::prepare(file, src, base).ok()?;
    let prog = crate::parser::parse_program(file, &prepared.source);
    if !prog.errors.is_empty() {
        return None;
    }
    match run(&prog) {
        Ok(Outcome::Done) => {
            let output = take_output();
            Some(crate::vm::RunOutcome {
                output,
                reports: Vec::new(),
                value: crate::value::Value::Null,
                steps: 0,
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn run_src(src: &str) -> Option<String> {
        let prog = crate::parser::parse_program("t.co", src);
        if !prog.errors.is_empty() {
            return None;
        }
        match run(&prog).ok()? {
            Outcome::Done => Some(take_output()),
            _ => None,
        }
    }

    #[test]
    fn jit_sum_loop() {
        let out = run_src("int s = 0\nfor i in range(1, 1001)\n    s = s + i\nprint(s)").expect("supported");
        assert_eq!(out, "500500\n");
    }

    #[test]
    fn jit_func_and_if() {
        let src = "func fib(int n)\n    if (n < 2)\n        return n\n    return fib(n - 1) + fib(n - 2)\nprint(fib(20))";
        let out = run_src(src).expect("supported");
        assert_eq!(out, "6765\n");
    }

    #[test]
    fn jit_while_break() {
        let src = "int i = 0\nwhile (1)\n    i += 1\n    if (i == 7)\n        break\nprint(i)";
        let out = run_src(src).expect("supported");
        assert_eq!(out, "7\n");
    }

    #[test]
    fn jit_falls_back_on_string_ops() {
        assert!(run_src("s = \"a\" + \"b\"\nprint(s)").is_none());
    }

    #[test]
    fn jit_speed_loop() {
        let src = "int s = 0\nfor i in range(0, 3000000)\n    s = s + i * 2 - 1\nprint(s)";
        let t = std::time::Instant::now();
        let out = run_src(src).expect("supported");
        println!("jit 3M loop: {:?} out={}", t.elapsed(), out.trim());
    }
}
#[cfg(test)]
mod bench {
    use std::time::Instant;

    #[test]
    fn vm_vs_jit() {
        let src = "int s = 0\nfor i in range(0, 3000000)\n    s = s + i * 2 - 1\nprint(s)";
        let t = Instant::now();
        let a = crate::api::run_text(src).expect("vm");
        let d1 = t.elapsed();
        let t2 = Instant::now();
        let b = super::tests::run_src(src).expect("jit");
        let d2 = t2.elapsed();
        println!("VM {:?} -> {} | JIT {:?} -> {}", d1, a.trim(), d2, b.trim());
        assert_eq!(a, b);
    }
}

#[cfg(test)]
mod tests2 {
    use super::*;

    #[test]
    fn jit_div_mod() {
        let prog = crate::parser::parse_program("t.co", "int a = 17\nint b = 5\nprint(a / b)\nprint(a % b)");
        assert!(prog.errors.is_empty());
        let out = match run(&prog).unwrap() {
            Outcome::Done => take_output(),
            _ => String::from("unsupported"),
        };
        println!("div/mod -> {:?}", out);
    }
}

#[cfg(test)]
mod parity {
    #[test]
    fn same_output_as_vm() {
        let src = "int s = 0\nint t = 1\nfor i in range(0, 200000)\n    s = s + i * 2 - 1\nfor i in range(0, 20000)\n    t = t * 3 % 1000003\nprint(s)\nprint(t)";
        let a = crate::api::run_text(src).expect("vm");
        let b = super::tests::run_src(src).expect("jit");
        println!("VM={} JIT={}", a.replace('\n', "|"), b.replace('\n', "|"));
        assert_eq!(a, b);
    }
}
