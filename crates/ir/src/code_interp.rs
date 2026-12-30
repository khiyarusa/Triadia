//! Stage 43 interpreter for the safe GDScript subset. Runs the same AST that
//! validation approved; API calls become explicit effects applied by the
//! sandbox host (Rust graph simulator or generated Godot runtime).

use crate::code::{
    analyze_source, AugOp, BinOp, CodeConfig, Expr, Program, Stmt, UnOp, CODE_API_FUNCTIONS,
    CODE_MAX_RUNTIME_OPS,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub enum CVal {
    Num(f64),
    Bool(bool),
    Str(String),
    Null,
}

impl CVal {
    pub fn to_json(&self) -> Value {
        match self {
            CVal::Num(n) => json!(n),
            CVal::Bool(b) => json!(b),
            CVal::Str(s) => json!(s),
            CVal::Null => Value::Null,
        }
    }
    pub fn from_json(v: &Value) -> Self {
        match v {
            Value::Number(n) => CVal::Num(n.as_f64().unwrap_or(0.0)),
            Value::Bool(b) => CVal::Bool(*b),
            Value::String(s) => CVal::Str(s.clone()),
            _ => CVal::Null,
        }
    }
    fn truthy(&self) -> bool {
        match self {
            CVal::Num(n) => *n != 0.0,
            CVal::Bool(b) => *b,
            CVal::Str(s) => !s.is_empty(),
            CVal::Null => false,
        }
    }
    fn num(&self) -> f64 {
        match self {
            CVal::Num(n) => *n,
            CVal::Bool(b) => {
                if *b {
                    1.0
                } else {
                    0.0
                }
            }
            CVal::Str(s) => s.trim().parse().unwrap_or(0.0),
            CVal::Null => 0.0,
        }
    }
    fn as_str(&self) -> String {
        match self {
            CVal::Num(n) => {
                if (n - n.round()).abs() < 1e-9 {
                    format!("{}", n.round() as i64)
                } else {
                    format!("{n}")
                }
            }
            CVal::Bool(b) => b.to_string(),
            CVal::Str(s) => s.clone(),
            CVal::Null => "null".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CodeEffect {
    AddScore(f64),
    SetVar(String, CVal),
    PlaySound(String),
    TriggerGraph(String, String),
    Log(String),
    Spawn(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeRunError {
    pub code: String,
    pub message_fa: String,
    pub message_en: String,
    pub hint_fa: String,
    pub hint_en: String,
}

impl CodeRunError {
    fn new(
        code: &str,
        fa: impl Into<String>,
        en: impl Into<String>,
        hfa: impl Into<String>,
        hen: impl Into<String>,
    ) -> Self {
        Self {
            code: code.into(),
            message_fa: fa.into(),
            message_en: en.into(),
            hint_fa: hfa.into(),
            hint_en: hen.into(),
        }
    }
}

struct Env {
    vars: BTreeMap<String, CVal>,
    effects: Vec<CodeEffect>,
    ops: u32,
    max_ops: u32,
}

fn eval_expr(
    prog: &Program,
    expr: &Expr,
    env: &mut Env,
    depth: usize,
) -> Result<CVal, CodeRunError> {
    env.ops += 1;
    if env.ops > env.max_ops {
        return Err(CodeRunError::new(
            "CODE_RUNTIME_LIMIT",
            "کد در این فریم از سقف گام‌ها گذشت و متوقف شد؛ بازی سالم موند.",
            "The code exceeded the per-frame step cap and was stopped; the game stayed safe.",
            "حلقه‌ها یا کارهای تکراری کد رو کمتر کن.",
            "Reduce loops or repeated work in the code.",
        ));
    }
    match expr {
        Expr::Num(n) => Ok(CVal::Num(*n)),
        Expr::Str(s) => Ok(CVal::Str(s.clone())),
        Expr::Bool(b) => Ok(CVal::Bool(*b)),
        Expr::Null => Ok(CVal::Null),
        Expr::Var(name) => Ok(env.vars.get(name).cloned().unwrap_or(CVal::Null)),
        Expr::Un(op, inner) => {
            let v = eval_expr(prog, inner, env, depth)?;
            Ok(match op {
                UnOp::Neg => CVal::Num(-v.num()),
                UnOp::Not => CVal::Bool(!v.truthy()),
            })
        }
        Expr::Bin(op, a, b) => {
            if matches!(op, BinOp::And) {
                let l = eval_expr(prog, a, env, depth)?;
                if !l.truthy() {
                    return Ok(CVal::Bool(false));
                }
                return Ok(CVal::Bool(eval_expr(prog, b, env, depth)?.truthy()));
            }
            if matches!(op, BinOp::Or) {
                let l = eval_expr(prog, a, env, depth)?;
                if l.truthy() {
                    return Ok(CVal::Bool(true));
                }
                return Ok(CVal::Bool(eval_expr(prog, b, env, depth)?.truthy()));
            }
            let l = eval_expr(prog, a, env, depth)?;
            let r = eval_expr(prog, b, env, depth)?;
            Ok(match op {
                BinOp::Add => {
                    if matches!(l, CVal::Str(_)) || matches!(r, CVal::Str(_)) {
                        CVal::Str(format!("{}{}", l.as_str(), r.as_str()))
                    } else {
                        CVal::Num(l.num() + r.num())
                    }
                }
                BinOp::Sub => CVal::Num(l.num() - r.num()),
                BinOp::Mul => CVal::Num(l.num() * r.num()),
                BinOp::Div => {
                    if r.num() == 0.0 {
                        CVal::Num(0.0)
                    } else {
                        CVal::Num(l.num() / r.num())
                    }
                }
                BinOp::Mod => {
                    if r.num() == 0.0 {
                        CVal::Num(0.0)
                    } else {
                        CVal::Num(l.num() % r.num())
                    }
                }
                BinOp::Eq => CVal::Bool(val_eq(&l, &r)),
                BinOp::Ne => CVal::Bool(!val_eq(&l, &r)),
                BinOp::Lt => CVal::Bool(l.num() < r.num()),
                BinOp::Le => CVal::Bool(l.num() <= r.num()),
                BinOp::Gt => CVal::Bool(l.num() > r.num()),
                BinOp::Ge => CVal::Bool(l.num() >= r.num()),
                BinOp::And | BinOp::Or => CVal::Bool(false),
            })
        }
        Expr::Call(name, args) => {
            let mut vals = Vec::new();
            for a in args {
                vals.push(eval_expr(prog, a, env, depth)?);
            }
            if CODE_API_FUNCTIONS.contains(&name.as_str()) {
                return Ok(call_api(name, vals, env));
            }
            match name.as_str() {
                "str" => {
                    return Ok(CVal::Str(
                        vals.first().map(|v| v.as_str()).unwrap_or_default(),
                    ))
                }
                "int" => {
                    return Ok(CVal::Num(
                        vals.first().map(|v| v.num().trunc()).unwrap_or(0.0),
                    ))
                }
                "float" => return Ok(CVal::Num(vals.first().map(|v| v.num()).unwrap_or(0.0))),
                "bool" => {
                    return Ok(CVal::Bool(
                        vals.first().map(|v| v.truthy()).unwrap_or(false),
                    ))
                }
                "min" => {
                    let a = vals.first().map(|v| v.num()).unwrap_or(0.0);
                    let b = vals.get(1).map(|v| v.num()).unwrap_or(0.0);
                    return Ok(CVal::Num(a.min(b)));
                }
                "max" => {
                    let a = vals.first().map(|v| v.num()).unwrap_or(0.0);
                    let b = vals.get(1).map(|v| v.num()).unwrap_or(0.0);
                    return Ok(CVal::Num(a.max(b)));
                }
                "clamp" => {
                    let x = vals.first().map(|v| v.num()).unwrap_or(0.0);
                    let lo = vals.get(1).map(|v| v.num()).unwrap_or(0.0);
                    let hi = vals.get(2).map(|v| v.num()).unwrap_or(0.0);
                    return Ok(CVal::Num(x.max(lo.min(hi)).min(hi.max(lo))));
                }
                _ => {}
            }
            if let Some(f) = prog.function(name) {
                if depth >= 8 {
                    return Err(CodeRunError::new(
                        "CODE_RUNTIME_DEPTH",
                        "صدا زدن‌های تو در توی کد زیاد شد و متوقف شد.",
                        "Nested code calls got too deep and were stopped.",
                        "صدا زدن توابع رو ساده‌تر کن.",
                        "Simplify the function calls.",
                    ));
                }
                let (val, new_effects) = run_function_inner(prog, &f.name, vals, env, depth + 1)?;
                env.effects.extend(new_effects);
                return Ok(val);
            }
            Err(CodeRunError::new(
                "CODE_UNKNOWN_CALL",
                format!("تابع «{name}» در اجرا پیدا نشد."),
                format!("Function \"{name}\" was not found at runtime."),
                "اسم تابع رو چک کن یا از api_های مجاز استفاده کن.",
                "Check the function name or use an allowed api_ helper.",
            ))
        }
    }
}

fn val_eq(a: &CVal, b: &CVal) -> bool {
    match (a, b) {
        (CVal::Num(x), CVal::Num(y)) => (x - y).abs() < 1e-9,
        (CVal::Bool(x), CVal::Bool(y)) => x == y,
        (CVal::Str(x), CVal::Str(y)) => x == y,
        (CVal::Null, CVal::Null) => true,
        _ => false,
    }
}

fn call_api(name: &str, vals: Vec<CVal>, env: &mut Env) -> CVal {
    match name {
        "api_add_score" => {
            env.effects.push(CodeEffect::AddScore(
                vals.first().map(|v| v.num()).unwrap_or(0.0),
            ));
            CVal::Null
        }
        "api_get_var" => {
            let key = vals.first().map(|v| v.as_str()).unwrap_or_default();
            env.vars.get(&key).cloned().unwrap_or(CVal::Null)
        }
        "api_set_var" => {
            let key = vals.first().map(|v| v.as_str()).unwrap_or_default();
            let value = vals.get(1).cloned().unwrap_or(CVal::Null);
            env.vars.insert(key.clone(), value.clone());
            env.effects.push(CodeEffect::SetVar(key, value));
            CVal::Null
        }
        "api_play_sound" => {
            let hook = vals.first().map(|v| v.as_str()).unwrap_or_default();
            if crate::audio::SFX_HOOKS.contains(&hook.as_str()) {
                env.effects.push(CodeEffect::PlaySound(hook));
            }
            CVal::Null
        }
        "api_trigger_graph" => {
            let event = vals.first().map(|v| v.as_str()).unwrap_or_default();
            let payload = vals.get(1).map(|v| v.as_str()).unwrap_or_default();
            env.effects.push(CodeEffect::TriggerGraph(event, payload));
            CVal::Null
        }
        "api_log" => {
            let text = vals.first().map(|v| v.as_str()).unwrap_or_default();
            if text.len() <= 160 {
                env.effects.push(CodeEffect::Log(text));
            }
            CVal::Null
        }
        "api_spawn" => {
            let tag = vals.first().map(|v| v.as_str()).unwrap_or_default();
            if !tag.is_empty() && tag.len() <= 64 {
                env.effects.push(CodeEffect::Spawn(tag));
            }
            CVal::Null
        }
        _ => CVal::Null,
    }
}

fn exec_stmts(
    prog: &Program,
    stmts: &[Stmt],
    env: &mut Env,
    depth: usize,
) -> Result<(Option<CVal>, bool, bool), CodeRunError> {
    for s in stmts {
        env.ops += 1;
        if env.ops > env.max_ops {
            return Err(CodeRunError::new(
                "CODE_RUNTIME_LIMIT",
                "کد در این فریم از سقف گام‌ها گذشت و متوقف شد؛ بازی سالم موند.",
                "The code exceeded the per-frame step cap and was stopped; the game stayed safe.",
                "حلقه‌ها یا کارهای تکراری کد رو کمتر کن.",
                "Reduce loops or repeated work in the code.",
            ));
        }
        match s {
            Stmt::Pass => {}
            Stmt::Break { .. } => return Ok((None, true, false)),
            Stmt::Continue { .. } => return Ok((None, false, true)),
            Stmt::Var { name, init, .. } => {
                let v = eval_expr(prog, init, env, depth)?;
                env.vars.insert(name.clone(), v);
            }
            Stmt::Assign { name, value, .. } => {
                let v = eval_expr(prog, value, env, depth)?;
                env.vars.insert(name.clone(), v);
            }
            Stmt::AugAssign {
                name, op, value, ..
            } => {
                let rhs = eval_expr(prog, value, env, depth)?;
                let cur = env.vars.get(name).cloned().unwrap_or(CVal::Num(0.0));
                let nv = match op {
                    AugOp::Add => {
                        if matches!(cur, CVal::Str(_)) {
                            CVal::Str(format!("{}{}", cur.as_str(), rhs.as_str()))
                        } else {
                            CVal::Num(cur.num() + rhs.num())
                        }
                    }
                    AugOp::Sub => CVal::Num(cur.num() - rhs.num()),
                    AugOp::Mul => CVal::Num(cur.num() * rhs.num()),
                    AugOp::Div => {
                        if rhs.num() == 0.0 {
                            CVal::Num(0.0)
                        } else {
                            CVal::Num(cur.num() / rhs.num())
                        }
                    }
                };
                env.vars.insert(name.clone(), nv);
            }
            Stmt::If {
                branches,
                else_body,
                ..
            } => {
                let mut done = false;
                for (cond, body, _) in branches {
                    let c = eval_expr(prog, cond, env, depth)?;
                    if c.truthy() {
                        let (ret, brk, cont) = exec_stmts(prog, body, env, depth)?;
                        if ret.is_some() || brk || cont {
                            return Ok((ret, brk, cont));
                        }
                        done = true;
                        break;
                    }
                }
                if !done {
                    let (ret, brk, cont) = exec_stmts(prog, else_body, env, depth)?;
                    if ret.is_some() || brk || cont {
                        return Ok((ret, brk, cont));
                    }
                }
            }
            Stmt::For {
                var,
                start,
                end,
                body,
                ..
            } => {
                for i in *start..*end {
                    env.vars.insert(var.clone(), CVal::Num(i as f64));
                    let (ret, brk, cont) = exec_stmts(prog, body, env, depth)?;
                    if ret.is_some() {
                        return Ok((ret, false, false));
                    }
                    if brk {
                        break;
                    }
                    if cont {
                        continue;
                    }
                }
            }
            Stmt::Return { value, .. } => {
                let v = match value {
                    Some(e) => Some(eval_expr(prog, e, env, depth)?),
                    None => None,
                };
                return Ok((v, false, false));
            }
            Stmt::ExprStmt { expr, .. } => {
                eval_expr(prog, expr, env, depth)?;
            }
            Stmt::Func { .. } => {}
        }
    }
    Ok((None, false, false))
}

fn run_function_inner(
    prog: &Program,
    name: &str,
    args: Vec<CVal>,
    parent: &mut Env,
    depth: usize,
) -> Result<(CVal, Vec<CodeEffect>), CodeRunError> {
    let Some(f) = prog.function(name) else {
        return Err(CodeRunError::new(
            "CODE_UNKNOWN_FUNCTION",
            format!("تابع «{name}» در کد نیست."),
            format!("Function \"{name}\" is not in the code."),
            "اسم تابع رو چک کن.",
            "Check the function name.",
        ));
    };
    let mut env = Env {
        vars: BTreeMap::new(),
        effects: Vec::new(),
        ops: 0,
        max_ops: parent.max_ops.saturating_sub(parent.ops).max(1),
    };
    for (i, p) in f.params.iter().enumerate() {
        env.vars
            .insert(p.clone(), args.get(i).cloned().unwrap_or(CVal::Null));
    }
    let (ret, _, _) = exec_stmts(prog, &f.body, &mut env, depth)?;
    parent.ops += env.ops;
    Ok((ret.unwrap_or(CVal::Null), env.effects))
}

/// Runs one user function with graph variable snapshot and returns value plus
/// API effects in execution order.
pub fn run_function(
    prog: &Program,
    name: &str,
    args: Vec<CVal>,
    graph_vars: &BTreeMap<String, CVal>,
    max_ops: u32,
) -> Result<(CVal, Vec<CodeEffect>), CodeRunError> {
    let Some(func) = prog.function(name) else {
        return Err(CodeRunError::new(
            "CODE_UNKNOWN_FUNCTION",
            format!("تابع «{name}» در کد نیست."),
            format!("Function \"{name}\" is not in the code."),
            "اسم تابع رو چک کن.",
            "Check the function name.",
        ));
    };
    let mut env = Env {
        vars: graph_vars.clone(),
        effects: Vec::new(),
        ops: 0,
        max_ops: if max_ops == 0 {
            CODE_MAX_RUNTIME_OPS
        } else {
            max_ops
        },
    };
    for (i, p) in func.params.iter().enumerate() {
        env.vars
            .insert(p.clone(), args.get(i).cloned().unwrap_or(CVal::Null));
    }
    let (ret, _, _) = exec_stmts(prog, &func.body, &mut env, 0)?;
    Ok((ret.unwrap_or(CVal::Null), env.effects))
}

pub fn analyze_source_json(source: &str, module_id: &str) -> Value {
    match analyze_source(source, module_id) {
        Ok(prog) => json!({
            "valid": true,
            "functions": prog.functions.iter().map(|f| json!({"name": f.name, "params": f.params, "line": f.line})).collect::<Vec<_>>(),
            "issues": [],
        }),
        Err(errs) => json!({"valid": false, "functions": [], "issues": errs}),
    }
}

/// Parses and runs a module's on_start function (used by quick tests/tools).
pub fn run_module_start(
    config: &CodeConfig,
) -> Result<Vec<CodeEffect>, Vec<crate::code::CodeIssue>> {
    let prog = crate::code::combined_program(config)?;
    let vars = BTreeMap::new();
    let mut out = Vec::new();
    if prog.function("on_start").is_some() {
        if let Ok((_, effects)) =
            run_function(&prog, "on_start", vec![], &vars, CODE_MAX_RUNTIME_OPS)
        {
            out.extend(effects);
        }
    }
    Ok(out)
}
