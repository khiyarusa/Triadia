//! Stage 42 deterministic graph evaluator + debug timeline + sentence parser.
//! The same semantics are mirrored by the generated Godot runtime script so
//! Three.js/Play/export agree with the Rust core.

use crate::code::{combined_program, CodeConfig, CODE_MAX_RUNTIME_OPS};
use crate::code_interp::{run_function, CVal, CodeEffect};
use crate::graph::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GraphFire {
    pub tick: u32,
    pub node_id: String,
    pub kind: String,
    pub text_fa: String,
    pub text_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GraphFrame {
    pub tick: u32,
    pub firing_node_ids: Vec<String>,
    pub score: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GraphSimInput {
    pub tick: u32,
    /// start | touch | key
    pub event: String,
    #[serde(default)]
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GraphState {
    pub vars: BTreeMap<String, Value>,
    pub score: f64,
    pub won: bool,
    pub restarts: u32,
    pub sounds: Vec<String>,
    pub spawned: Vec<String>,
    pub messages: Vec<String>,
    pub fires: Vec<GraphFire>,
    pub frames: Vec<GraphFrame>,
    pub budget_exceeded: bool,
    pub max_nodes_in_frame: usize,
    pub code_errors: Vec<String>,
}

impl GraphState {
    pub fn summary_value(&self) -> Value {
        json!({
            "vars": self.vars,
            "score": self.score,
            "won": self.won,
            "restarts": self.restarts,
            "sounds": self.sounds,
            "spawned": self.spawned,
            "messages": self.messages,
            "budgetExceeded": self.budget_exceeded,
            "maxNodesInFrame": self.max_nodes_in_frame,
            "codeErrors": self.code_errors,
        })
    }
}

fn value_number(v: &Value) -> Option<f64> {
    v.as_f64()
}

fn compare_values(a: &Value, op: &str, b: &Value) -> bool {
    if op == "eq" || op == "ne" {
        let eq = match (a, b) {
            (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
            (Value::Bool(x), Value::Bool(y)) => x == y,
            (Value::String(x), Value::String(y)) => x == y,
            _ => a == b,
        };
        return if op == "eq" { eq } else { !eq };
    }
    let (Some(x), Some(y)) = (a.as_f64(), b.as_f64()) else {
        return false;
    };
    match op {
        "lt" => x < y,
        "lte" => x <= y,
        "gt" => x > y,
        "gte" => x >= y,
        _ => false,
    }
}

fn resolve_number(graph: &BehaviorGraph, node: &GraphNode, pin: &str, fallback: f64) -> f64 {
    if let Some(edge) = graph
        .edges
        .iter()
        .find(|e| e.to == node.id && e.to_pin == pin)
    {
        if let Some(src) = graph.nodes.iter().find(|n| n.id == edge.from) {
            if src.kind == "value_number" {
                return src.amount;
            }
            if src.kind == "value_bool" {
                return if src.flag { 1.0 } else { 0.0 };
            }
        }
    }
    fallback
}

fn resolve_text(graph: &BehaviorGraph, node: &GraphNode, pin: &str, fallback: &str) -> String {
    if let Some(edge) = graph
        .edges
        .iter()
        .find(|e| e.to == node.id && e.to_pin == pin)
    {
        if let Some(src) = graph.nodes.iter().find(|n| n.id == edge.from) {
            if src.kind == "value_text" {
                return src.text.clone();
            }
        }
    }
    fallback.to_string()
}

fn chance_hit(tick: u32, node_id: &str, percent: f64) -> bool {
    if percent >= 100.0 {
        return true;
    }
    if percent <= 0.0 {
        return false;
    }
    let mut h: u64 = 0;
    for b in node_id.bytes() {
        h = (h * 31 + b as u64) % 1_000_003;
    }
    h = (h + tick as u64 * 17) % 1_000_003;
    ((h % 100) as f64) < percent
}

#[derive(Clone)]
struct TimerState {
    remaining: f64,
    seconds: f64,
    repeating: bool,
}

struct Sim<'a> {
    graph: &'a BehaviorGraph,
    code: Option<&'a crate::code::Program>,
    state: &'a mut GraphState,
    timers: &'a mut BTreeMap<String, TimerState>,
    tick: u32,
    budget: usize,
    fired_this_tick: Vec<String>,
    code_depth: usize,
}

impl<'a> Sim<'a> {
    fn mark_fired(&mut self, id: &str) {
        let sid = id.to_string();
        if !self.fired_this_tick.contains(&sid) {
            self.fired_this_tick.push(sid);
        }
        if self.fired_this_tick.len() > self.state.max_nodes_in_frame {
            self.state.max_nodes_in_frame = self.fired_this_tick.len();
        }
    }

    fn call_code(&mut self, name: &str, args: Vec<CVal>) {
        if self.code_depth >= 8 {
            self.state.budget_exceeded = true;
            return;
        }
        let Some(prog) = self.code else {
            return;
        };
        if prog.function(name).is_none() {
            return;
        }
        let mut vars = BTreeMap::new();
        for (k, v) in &self.state.vars {
            vars.insert(k.clone(), CVal::from_json(v));
        }
        self.code_depth += 1;
        match run_function(prog, name, args, &vars, CODE_MAX_RUNTIME_OPS) {
            Ok((_, effects)) => self.apply_effects(effects),
            Err(err) => {
                if err.code == "CODE_RUNTIME_LIMIT" || err.code == "CODE_RUNTIME_DEPTH" {
                    self.state.budget_exceeded = true;
                }
                if self.state.code_errors.len() < 8 {
                    self.state.code_errors.push(err.code.clone());
                }
            }
        }
        self.code_depth -= 1;
    }

    fn apply_effects(&mut self, effects: Vec<CodeEffect>) {
        for eff in effects {
            match eff {
                CodeEffect::AddScore(a) => self.state.score += a,
                CodeEffect::SetVar(k, v) => {
                    self.state.vars.insert(k, v.to_json());
                }
                CodeEffect::PlaySound(h) => self.state.sounds.push(h),
                CodeEffect::Spawn(t) => self.state.spawned.push(t),
                CodeEffect::Log(t) => self.state.messages.push(t),
                CodeEffect::TriggerGraph(ev, _payload) => {
                    let ids: Vec<String> = self
                        .graph
                        .nodes
                        .iter()
                        .filter(|n| n.kind == "event_code" && n.text == ev)
                        .map(|n| n.id.clone())
                        .collect();
                    for id in ids {
                        self.exec_from(&id, "exec");
                    }
                }
            }
        }
    }

    fn exec_from(&mut self, start: &str, from_pin: &str) {
        let mut cur = start.to_string();
        let mut pin = from_pin.to_string();
        loop {
            if self.fired_this_tick.len() >= self.budget {
                self.state.budget_exceeded = true;
                break;
            }
            let Some(node) = self.graph.nodes.iter().find(|n| n.id == cur).cloned() else {
                break;
            };
            self.mark_fired(&node.id);
            let text_fa = describe_node(self.graph, &node, true);
            let text_en = describe_node(self.graph, &node, false);
            self.state.fires.push(GraphFire {
                tick: self.tick,
                node_id: node.id.clone(),
                kind: node.kind.clone(),
                text_fa,
                text_en,
            });
            match node.kind.as_str() {
                "condition_compare" => {
                    let var_val = self
                        .state
                        .vars
                        .get(&node.var)
                        .cloned()
                        .unwrap_or(Value::Null);
                    let hit = compare_values(&var_val, &node.op, &node.value);
                    let next_pin = if hit { "true" } else { "false" };
                    let Some(edge) = self
                        .graph
                        .edges
                        .iter()
                        .find(|e| e.from == node.id && e.from_pin == next_pin)
                    else {
                        break;
                    };
                    cur = edge.to.clone();
                    pin = "exec".into();
                    continue;
                }
                "condition_chance" => {
                    let hit = chance_hit(self.tick, &node.id, node.amount);
                    let next_pin = if hit { "true" } else { "false" };
                    let Some(edge) = self
                        .graph
                        .edges
                        .iter()
                        .find(|e| e.from == node.id && e.from_pin == next_pin)
                    else {
                        break;
                    };
                    cur = edge.to.clone();
                    pin = "exec".into();
                    continue;
                }
                "action_score" => {
                    let amount = resolve_number(self.graph, &node, "amount", node.amount);
                    self.state.score += amount;
                }
                "action_set_var" => {
                    let current = self
                        .state
                        .vars
                        .get(&node.var)
                        .cloned()
                        .unwrap_or(Value::Null);
                    let new_val = match node.op.as_str() {
                        "add" => {
                            let a = value_number(&current).unwrap_or(0.0);
                            let b = value_number(&node.value).unwrap_or(0.0);
                            json!(a + b)
                        }
                        "sub" => {
                            let a = value_number(&current).unwrap_or(0.0);
                            let b = value_number(&node.value).unwrap_or(0.0);
                            json!(a - b)
                        }
                        "mul" => {
                            let a = value_number(&current).unwrap_or(0.0);
                            let b = value_number(&node.value).unwrap_or(0.0);
                            json!(a * b)
                        }
                        _ => node.value.clone(),
                    };
                    self.state.vars.insert(node.var.clone(), new_val);
                }
                "action_sound" => self.state.sounds.push(node.text.clone()),
                "action_spawn" => self.state.spawned.push(node.text.clone()),
                "action_text" => {
                    let text = resolve_text(self.graph, &node, "text", &node.text);
                    self.state.messages.push(text);
                }
                "action_timer" => {
                    if let Some(t) = self.timers.get_mut(&node.text) {
                        let seconds = if node.seconds > 0.0 {
                            node.seconds
                        } else {
                            t.seconds
                        };
                        t.remaining = seconds;
                        t.seconds = seconds;
                    } else {
                        let seconds = if node.seconds > 0.0 {
                            node.seconds
                        } else {
                            1.0
                        };
                        self.timers.insert(
                            node.text.clone(),
                            TimerState {
                                remaining: seconds,
                                seconds,
                                repeating: false,
                            },
                        );
                    }
                }
                "action_win" => self.state.won = true,
                "action_restart" => self.state.restarts += 1,
                "action_call_code" => {
                    let fname = node.text.clone();
                    self.call_code(&fname, vec![]);
                }
                _ => {}
            }
            let next = self.graph.edges.iter().find(|e| {
                e.from == node.id
                    && e.from_pin == pin
                    && pins_for(
                        self.graph
                            .nodes
                            .iter()
                            .find(|n| n.id == e.to)
                            .map(|n| n.kind.as_str())
                            .unwrap_or(""),
                    )
                    .into_iter()
                    .find(|p| p.id == e.to_pin)
                    .map(|p| p.kind == "exec" && p.direction == "in")
                    .unwrap_or(false)
            });
            let Some(edge) = next else {
                break;
            };
            cur = edge.to.clone();
            pin = "exec".into();
        }
    }
}

/// Simulates `ticks` frames (60 Hz) of a graph with optional safe code modules.
/// Start event fires once at tick 0; explicit touch/key/code inputs apply; code
/// `on_tick(delta)` runs each frame like the generated Godot runtime; timers
/// count down in seconds; `budget` caps graph nodes executed per tick.
pub fn simulate_graph_with_code(
    graph: &BehaviorGraph,
    code: Option<&CodeConfig>,
    ticks: u32,
    inputs: &[GraphSimInput],
    budget: usize,
) -> GraphState {
    let program = code.and_then(|c| combined_program(c).ok());
    let mut vars = BTreeMap::new();
    for v in &graph.variables {
        vars.insert(v.id.clone(), v.initial.clone());
    }
    let mut timers: BTreeMap<String, TimerState> = BTreeMap::new();
    for t in &graph.timers {
        timers.insert(
            t.id.clone(),
            TimerState {
                remaining: -1.0,
                seconds: t.seconds,
                repeating: t.repeating,
            },
        );
    }
    let mut state = GraphState {
        vars,
        score: 0.0,
        won: false,
        restarts: 0,
        sounds: Vec::new(),
        spawned: Vec::new(),
        messages: Vec::new(),
        fires: Vec::new(),
        frames: Vec::new(),
        budget_exceeded: false,
        max_nodes_in_frame: 0,
        code_errors: Vec::new(),
    };
    let budget = budget.max(1);
    let dt = 1.0 / 60.0;
    let mut sim = Sim {
        graph,
        code: program.as_ref(),
        state: &mut state,
        timers: &mut timers,
        tick: 0,
        budget,
        fired_this_tick: Vec::new(),
        code_depth: 0,
    };
    if sim.code.and_then(|p| p.function("on_start")).is_some() {
        sim.call_code("on_start", vec![]);
    }
    for tick in 0..ticks {
        sim.tick = tick;
        sim.fired_this_tick.clear();
        if tick == 0 {
            let starts: Vec<String> = graph
                .nodes
                .iter()
                .filter(|n| n.kind == "event_start")
                .map(|n| n.id.clone())
                .collect();
            for id in starts {
                sim.exec_from(&id, "exec");
            }
        }
        for inp in inputs.iter().filter(|i| i.tick == tick) {
            let kind = match inp.event.as_str() {
                "touch" => "event_touch",
                "key" => "event_key",
                "code" => "event_code",
                _ => continue,
            };
            let matches: Vec<String> = graph
                .nodes
                .iter()
                .filter(|n| n.kind == kind && n.text == inp.text)
                .map(|n| n.id.clone())
                .collect();
            for id in matches {
                sim.exec_from(&id, "exec");
            }
        }
        if sim.code.and_then(|p| p.function("on_tick")).is_some() {
            sim.call_code("on_tick", vec![CVal::Num(dt)]);
        }
        let ticks_nodes: Vec<String> = graph
            .nodes
            .iter()
            .filter(|n| n.kind == "event_tick")
            .map(|n| n.id.clone())
            .collect();
        for id in ticks_nodes {
            sim.exec_from(&id, "exec");
        }
        let timer_ids: Vec<String> = sim
            .timers
            .iter()
            .filter(|(_, t)| t.remaining > 0.0)
            .map(|(k, _)| k.clone())
            .collect();
        for tid in timer_ids {
            let ring = {
                let t = sim.timers.get_mut(&tid).unwrap();
                t.remaining -= dt;
                if t.remaining <= 0.0 {
                    if t.repeating {
                        t.remaining = t.seconds;
                    } else {
                        t.remaining = -1.0;
                    }
                    true
                } else {
                    false
                }
            };
            if ring {
                let handlers: Vec<String> = graph
                    .nodes
                    .iter()
                    .filter(|n| n.kind == "event_timer" && n.text == tid)
                    .map(|n| n.id.clone())
                    .collect();
                for id in handlers {
                    sim.exec_from(&id, "exec");
                }
            }
        }
        if !sim.fired_this_tick.is_empty() {
            let frame = GraphFrame {
                tick,
                firing_node_ids: sim.fired_this_tick.clone(),
                score: sim.state.score,
            };
            sim.state.frames.push(frame);
        }
    }
    drop(sim);
    state
}

pub fn simulate_graph(
    graph: &BehaviorGraph,
    ticks: u32,
    inputs: &[GraphSimInput],
    budget: usize,
) -> GraphState {
    simulate_graph_with_code(graph, None, ticks, inputs, budget)
}

/// Runs the built-in demo/debug scenario for a graph: start, two coin touches,
/// timer ticks, third coin touch and win. Used by the UI debug timeline and
/// matching Godot `--graph-test=1` scenario.
pub fn simulate_demo(graph: &BehaviorGraph, budget: usize) -> GraphState {
    let inputs = vec![
        GraphSimInput {
            tick: 3,
            event: "touch".into(),
            text: "coin".into(),
        },
        GraphSimInput {
            tick: 20,
            event: "touch".into(),
            text: "coin".into(),
        },
        GraphSimInput {
            tick: 40,
            event: "touch".into(),
            text: "coin".into(),
        },
    ];
    simulate_graph(graph, 80, &inputs, budget)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GraphParseError {
    pub message_fa: String,
    pub message_en: String,
}

fn parse_err(fa: &str, en: &str) -> GraphParseError {
    GraphParseError {
        message_fa: fa.into(),
        message_en: en.into(),
    }
}

fn parse_literal(text: &str) -> Value {
    let t = text.trim();
    if let Ok(n) = t.parse::<f64>() {
        return json!(n);
    }
    if t == "true" || t == "بله" {
        return json!(true);
    }
    if t == "false" || t == "خیر" {
        return json!(false);
    }
    json!(t)
}

fn var_id_from_name(name: &str, vars: &mut Vec<GraphVariable>, _fa: bool) -> String {
    let n = name.trim();
    if let Some(existing) = vars
        .iter()
        .find(|v| v.name_fa == n || v.name_en == n || v.id == n)
    {
        return existing.id.clone();
    }
    let id = format!("v{}", vars.len() + 1);
    vars.push(GraphVariable {
        id: id.clone(),
        name_fa: n.to_string(),
        name_en: n.to_string(),
        kind: "number".into(),
        initial: json!(0),
        scope: "game".into(),
    });
    id
}

fn parse_event(part: &str, fa: bool, next_id: usize) -> Option<GraphNode> {
    let id = format!("n{next_id}");
    let p = part.trim();
    let mut node = GraphNode {
        id,
        kind: String::new(),
        var: String::new(),
        op: String::new(),
        amount: 1.0,
        flag: false,
        text: String::new(),
        seconds: 0.0,
        value: Value::Null,
        x: 40.0 + next_id as f64 * 220.0,
        y: 80.0,
    };
    if fa {
        if p == "وقتی بازی شروع شد" {
            node.kind = "event_start".into();
        } else if p == "هر فریم" {
            node.kind = "event_tick".into();
        } else if let Some(a) = p
            .strip_prefix("وقتی بازیکن به «")
            .and_then(|s| s.strip_suffix("» دست زد"))
        {
            node.kind = "event_touch".into();
            node.text = a.into();
        } else if let Some(a) = p
            .strip_prefix("وقتی کلید ")
            .and_then(|s| s.strip_suffix(" زده شد"))
        {
            node.kind = "event_key".into();
            node.text = a.into();
        } else if let Some(a) = p
            .strip_prefix("وقتی تایمر «")
            .and_then(|s| s.strip_suffix("» زنگ زد"))
        {
            node.kind = "event_timer".into();
            node.text = a.into();
        } else {
            return None;
        }
    } else if p == "When the game starts" {
        node.kind = "event_start".into();
    } else if p == "Every frame" {
        node.kind = "event_tick".into();
    } else if let Some(a) = p
        .strip_prefix("When the player touches \"")
        .and_then(|s| s.strip_suffix("\""))
    {
        node.kind = "event_touch".into();
        node.text = a.into();
    } else if let Some(a) = p
        .strip_prefix("When key ")
        .and_then(|s| s.strip_suffix(" is pressed"))
    {
        node.kind = "event_key".into();
        node.text = a.into();
    } else if let Some(a) = p
        .strip_prefix("When timer \"")
        .and_then(|s| s.strip_suffix("\" rings"))
    {
        node.kind = "event_timer".into();
        node.text = a.into();
    } else {
        return None;
    }
    Some(node)
}

fn parse_condition(
    text: &str,
    fa: bool,
    next_id: usize,
    vars: &mut Vec<GraphVariable>,
    timers: &mut Vec<GraphTimer>,
) -> Option<GraphNode> {
    let id = format!("n{next_id}");
    let mut node = GraphNode {
        id,
        kind: String::new(),
        var: String::new(),
        op: String::new(),
        amount: 1.0,
        flag: false,
        text: String::new(),
        seconds: 0.0,
        value: Value::Null,
        x: 40.0 + next_id as f64 * 220.0,
        y: 80.0,
    };
    let t = text.trim();
    if fa {
        if let Some(rest) = t.strip_prefix("با شانس ").and_then(|s| s.strip_suffix("٪")) {
            node.kind = "condition_chance".into();
            node.amount = rest.parse().ok()?;
            return Some(node);
        }
        let rest = t.strip_prefix("اگر ")?.strip_suffix(" باشه")?;
        let ops_fa = [
            (" بزرگتر یا مساوی ", "gte"),
            (" کوچکتر یا مساوی ", "lte"),
            (" بزرگتر از ", "gt"),
            (" کوچکتر از ", "lt"),
            (" نامساوی ", "ne"),
            (" برابر ", "eq"),
        ];
        for (pat, op) in ops_fa {
            if let Some((name, val)) = rest.split_once(pat) {
                node.kind = "condition_compare".into();
                node.op = op.into();
                node.var = var_id_from_name(name, vars, fa);
                node.value = parse_literal(val);
                return Some(node);
            }
        }
        None
    } else {
        if let Some(rest) = t
            .strip_prefix("with ")
            .and_then(|s| s.strip_suffix("% chance"))
        {
            node.kind = "condition_chance".into();
            node.amount = rest.parse().ok()?;
            return Some(node);
        }
        let rest = t.strip_prefix("if ")?;
        let ops_en = [
            (" is at least ", "gte"),
            (" is at most ", "lte"),
            (" is greater than ", "gt"),
            (" is less than ", "lt"),
            (" is not ", "ne"),
            (" equals ", "eq"),
        ];
        for (pat, op) in ops_en {
            if let Some((name, val)) = rest.split_once(pat) {
                node.kind = "condition_compare".into();
                node.op = op.into();
                node.var = var_id_from_name(name, vars, fa);
                node.value = parse_literal(val);
                return Some(node);
            }
        }
        let _ = timers;
        None
    }
}

fn parse_action(
    text: &str,
    fa: bool,
    next_id: usize,
    vars: &mut Vec<GraphVariable>,
    timers: &mut Vec<GraphTimer>,
) -> Option<GraphNode> {
    let id = format!("n{next_id}");
    let mut node = GraphNode {
        id,
        kind: String::new(),
        var: String::new(),
        op: String::new(),
        amount: 1.0,
        flag: false,
        text: String::new(),
        seconds: 0.0,
        value: Value::Null,
        x: 40.0 + next_id as f64 * 220.0,
        y: 80.0,
    };
    let t = text.trim();
    if fa {
        if t == "بازی را ببر" {
            node.kind = "action_win".into();
            return Some(node);
        }
        if t == "مرحله را از نو شروع کن" {
            node.kind = "action_restart".into();
            return Some(node);
        }
        if let Some(a) = t
            .strip_prefix("امتیاز را ")
            .and_then(|s| s.strip_suffix(" تا زیاد کن"))
        {
            node.kind = "action_score".into();
            node.amount = a.parse().ok()?;
            return Some(node);
        }
        if let Some(a) = t
            .strip_prefix("صدای ")
            .and_then(|s| s.strip_suffix(" را پخش کن"))
        {
            node.kind = "action_sound".into();
            node.text = a.into();
            return Some(node);
        }
        if let Some(a) = t
            .strip_prefix("یک جعبه با برچسب ")
            .and_then(|s| s.strip_suffix(" بساز"))
        {
            node.kind = "action_spawn".into();
            node.text = a.into();
            return Some(node);
        }
        if let Some(a) = t
            .strip_prefix("پیام ")
            .and_then(|s| s.strip_suffix(" را نشان بده"))
        {
            node.kind = "action_text".into();
            node.text = a.into();
            return Some(node);
        }
        if let Some(rest) = t.strip_prefix("تایمر ") {
            if let Some((tname, dur)) = rest.split_once(" را برای ") {
                if let Some(secs) = dur.strip_suffix(" ثانیه راه بینداز") {
                    node.kind = "action_timer".into();
                    node.text = tname.into();
                    node.seconds = secs.parse().ok()?;
                    if !timers.iter().any(|tm| tm.id == tname) {
                        timers.push(GraphTimer {
                            id: tname.into(),
                            name_fa: tname.into(),
                            name_en: tname.into(),
                            seconds: node.seconds,
                            repeating: false,
                        });
                    }
                    return Some(node);
                }
            }
        }
        if let Some((name, val)) = t
            .split_once(" را برابر ")
            .and_then(|(n, v)| v.strip_suffix(" کن").map(|v| (n, v)))
        {
            node.kind = "action_set_var".into();
            node.op = "set".into();
            node.var = var_id_from_name(name, vars, fa);
            node.value = parse_literal(val);
            return Some(node);
        }
        if let Some((name, val)) = t
            .split_once(" را ")
            .and_then(|(n, rest)| rest.split_once(" تا زیاد کن").map(|(v, _)| (n, v)))
        {
            node.kind = "action_set_var".into();
            node.op = "add".into();
            node.var = var_id_from_name(name, vars, fa);
            node.value = parse_literal(val);
            return Some(node);
        }
        if let Some((name, val)) = t
            .split_once(" را ")
            .and_then(|(n, rest)| rest.split_once(" تا کم کن").map(|(v, _)| (n, v)))
        {
            node.kind = "action_set_var".into();
            node.op = "sub".into();
            node.var = var_id_from_name(name, vars, fa);
            node.value = parse_literal(val);
            return Some(node);
        }
        if let Some((name, val)) = t
            .split_once(" را در ")
            .and_then(|(n, rest)| rest.strip_suffix(" ضرب کن").map(|v| (n, v)))
        {
            node.kind = "action_set_var".into();
            node.op = "mul".into();
            node.var = var_id_from_name(name, vars, fa);
            node.value = parse_literal(val);
            return Some(node);
        }
        None
    } else {
        if t == "win the game" {
            node.kind = "action_win".into();
            return Some(node);
        }
        if t == "restart the level" {
            node.kind = "action_restart".into();
            return Some(node);
        }
        if let Some(a) = t
            .strip_prefix("add ")
            .and_then(|s| s.strip_suffix(" points"))
        {
            node.kind = "action_score".into();
            node.amount = a.parse().ok()?;
            return Some(node);
        }
        if let Some(a) = t.strip_prefix("play sound ") {
            node.kind = "action_sound".into();
            node.text = a.into();
            return Some(node);
        }
        if let Some(a) = t.strip_prefix("spawn a box tagged ") {
            node.kind = "action_spawn".into();
            node.text = a.into();
            return Some(node);
        }
        if let Some(a) = t.strip_prefix("show message ") {
            node.kind = "action_text".into();
            node.text = a.into();
            return Some(node);
        }
        if let Some(rest) = t.strip_prefix("start timer ") {
            if let Some((tname, dur)) = rest.split_once(" for ") {
                if let Some(secs) = dur.strip_suffix(" seconds") {
                    node.kind = "action_timer".into();
                    node.text = tname.into();
                    node.seconds = secs.parse().ok()?;
                    if !timers.iter().any(|tm| tm.id == tname) {
                        timers.push(GraphTimer {
                            id: tname.into(),
                            name_fa: tname.into(),
                            name_en: tname.into(),
                            seconds: node.seconds,
                            repeating: false,
                        });
                    }
                    return Some(node);
                }
            }
        }
        if let Some((name, val)) = t.strip_prefix("set ").and_then(|s| s.split_once(" to ")) {
            node.kind = "action_set_var".into();
            node.op = "set".into();
            node.var = var_id_from_name(name, vars, fa);
            node.value = parse_literal(val);
            return Some(node);
        }
        if let Some((name, val)) = t
            .strip_prefix("increase ")
            .and_then(|s| s.split_once(" by "))
        {
            node.kind = "action_set_var".into();
            node.op = "add".into();
            node.var = var_id_from_name(name, vars, fa);
            node.value = parse_literal(val);
            return Some(node);
        }
        if let Some((name, val)) = t
            .strip_prefix("decrease ")
            .and_then(|s| s.split_once(" by "))
        {
            node.kind = "action_set_var".into();
            node.op = "sub".into();
            node.var = var_id_from_name(name, vars, fa);
            node.value = parse_literal(val);
            return Some(node);
        }
        if let Some((name, val)) = t
            .strip_prefix("multiply ")
            .and_then(|s| s.split_once(" by "))
        {
            node.kind = "action_set_var".into();
            node.op = "mul".into();
            node.var = var_id_from_name(name, vars, fa);
            node.value = parse_literal(val);
            return Some(node);
        }
        None
    }
}

/// Demo/debug scenario for hybrid graph+code projects.
pub fn simulate_demo_with_code(
    graph: &BehaviorGraph,
    code: &CodeConfig,
    budget: usize,
) -> GraphState {
    let inputs = vec![
        GraphSimInput {
            tick: 3,
            event: "touch".into(),
            text: "coin".into(),
        },
        GraphSimInput {
            tick: 20,
            event: "touch".into(),
            text: "coin".into(),
        },
        GraphSimInput {
            tick: 40,
            event: "touch".into(),
            text: "coin".into(),
        },
    ];
    simulate_graph_with_code(graph, Some(code), 80, &inputs, budget)
}

/// Graph-to-sentence-to-graph round-trip for linear chains (one event,
/// optional condition with true branch, sequential actions). Else branches and
/// chance fallback semantics are documented as a known gap in `docs/GRAPH.md`.
pub fn parse_sentences(
    sentences: &[String],
    fa: bool,
    graph_id: &str,
    name_fa: &str,
    name_en: &str,
) -> Result<BehaviorGraph, GraphParseError> {
    let mut graph = BehaviorGraph {
        id: graph_id.into(),
        name_fa: name_fa.into(),
        name_en: name_en.into(),
        description_fa: String::new(),
        description_en: String::new(),
        template_id: String::new(),
        nodes: Vec::new(),
        edges: Vec::new(),
        variables: Vec::new(),
        timers: Vec::new(),
    };
    let mut edge_seq = 0usize;
    for raw in sentences {
        let stripped = raw.trim().trim_end_matches(['.', '۔']);
        if stripped.is_empty() {
            continue;
        }
        let sep = if fa { "، " } else { ", " };
        let conj = if fa { " و " } else { " and " };
        let mut parts: Vec<String> = Vec::new();
        for piece in stripped.split(conj) {
            for seg in piece.split(sep) {
                let t = seg.trim();
                if !t.is_empty() {
                    parts.push(t.to_string());
                }
            }
        }
        if parts.len() < 2 {
            return Err(parse_err(
                "جملهٔ گراف قابل تبدیل به رفتار نیست.",
                "The graph sentence cannot be converted back into a behaviour.",
            ));
        }
        let event_part = parts.remove(0);
        let event_node = parse_event(&event_part, fa, graph.nodes.len()).ok_or_else(|| {
            parse_err(
                "رویداد جمله شناخته نشد.",
                "The sentence event was not recognised.",
            )
        })?;
        let mut prev = event_node.id.clone();
        let mut prev_pin = "exec".to_string();
        graph.nodes.push(event_node);
        let mut cond_parts: Vec<String> = Vec::new();
        let mut action_parts: Vec<String> = Vec::new();
        for part in parts {
            let p = part.trim();
            let cond_start = if fa {
                ["اگر ", "با شانس "]
            } else {
                ["if ", "with "]
            };
            if cond_start.iter().any(|k| p.starts_with(k)) {
                let then_marker = if fa { " آنگاه " } else { " then " };
                if let Some((cond_text, then_actions)) = p.split_once(then_marker) {
                    cond_parts.push(cond_text.trim().to_string());
                    for a in then_actions.split(if fa { " و " } else { " and " }) {
                        if !a.trim().is_empty() {
                            action_parts.push(a.trim().to_string());
                        }
                    }
                } else {
                    cond_parts.push(p.to_string());
                }
            } else if let Some(a) = p.strip_prefix(if fa { "آنگاه " } else { "then " }) {
                action_parts.push(a.to_string());
            } else {
                action_parts.push(p.to_string());
            }
        }
        if let Some(cond_text) = cond_parts.first() {
            let cond_node = parse_condition(
                cond_text,
                fa,
                graph.nodes.len(),
                &mut graph.variables,
                &mut graph.timers,
            )
            .ok_or_else(|| {
                parse_err(
                    "شرط جمله شناخته نشد.",
                    "The sentence condition was not recognised.",
                )
            })?;
            graph.nodes.push(cond_node.clone());
            graph.edges.push(GraphEdge {
                id: format!("e{edge_seq}"),
                from: prev.clone(),
                from_pin: prev_pin.clone(),
                to: cond_node.id.clone(),
                to_pin: "exec".into(),
            });
            edge_seq += 1;
            prev = cond_node.id.clone();
            prev_pin = "true".into();
            let mut prev_node = cond_node.id.clone();
            let mut prev_out = "true".to_string();
            for ap in &action_parts {
                let action = parse_action(
                    ap,
                    fa,
                    graph.nodes.len(),
                    &mut graph.variables,
                    &mut graph.timers,
                )
                .ok_or_else(|| {
                    parse_err(
                        "کنش جمله شناخته نشد.",
                        "The sentence action was not recognised.",
                    )
                })?;
                let aid = action.id.clone();
                graph.nodes.push(action);
                graph.edges.push(GraphEdge {
                    id: format!("e{edge_seq}"),
                    from: prev_node.clone(),
                    from_pin: prev_out.clone(),
                    to: aid.clone(),
                    to_pin: "exec".into(),
                });
                edge_seq += 1;
                prev_node = aid;
                prev_out = "exec".into();
            }
        } else {
            for ap in &action_parts {
                let action = parse_action(
                    ap,
                    fa,
                    graph.nodes.len(),
                    &mut graph.variables,
                    &mut graph.timers,
                )
                .ok_or_else(|| {
                    parse_err(
                        "کنش جمله شناخته نشد.",
                        "The sentence action was not recognised.",
                    )
                })?;
                let aid = action.id.clone();
                graph.nodes.push(action);
                graph.edges.push(GraphEdge {
                    id: format!("e{edge_seq}"),
                    from: prev.clone(),
                    from_pin: prev_pin.clone(),
                    to: aid.clone(),
                    to_pin: "exec".into(),
                });
                edge_seq += 1;
                prev = aid;
                prev_pin = "exec".into();
            }
        }
    }
    Ok(graph)
}

pub fn simulate_summary(state: &GraphState) -> Value {
    state.summary_value()
}
